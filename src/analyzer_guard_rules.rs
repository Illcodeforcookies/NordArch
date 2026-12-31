use super::analyzer_guard::{compile_globset, MAX_DISPLAY_LINES};
use super::analyzer_matcher::ExcludeMatcher;
use super::analyzer_resolve::reexport_exported_name;
use super::analyzer_types::{score_text, ArchitectureAnalysis, CanonicalFindMatch};
use crate::schema::{ArchSpec, CanonicalSeverity, CheckFinding, ObservedFile, Severity};
use globset::GlobSet;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalRatchetEntry {
    pub canonical_id: String,
    pub severity: CanonicalSeverity,
    pub path: String,
    pub base_count: usize,
    pub current_count: usize,
    pub delta: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_lines: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_symbols: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BriefCanonicalBlock {
    pub id: String,
    pub relation: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_symbols: Vec<String>,
    pub severity: CanonicalSeverity,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
}

pub(super) fn check_canonical_blocks(
    spec: &ArchSpec,
    files: &[ObservedFile],
    strict: bool,
    findings: &mut BTreeSet<CheckFinding>,
) {
    if spec.canonical_blocks.is_empty() {
        return;
    }
    let missing_sev = if strict { Severity::Red } else { Severity::Yellow };

    for cb in &spec.canonical_blocks {
        let mut owner_files: Vec<&ObservedFile> = Vec::new();
        let mut seen_owners = BTreeSet::new();
        for pat in &cb.owner_paths {
            let Ok(gs) = compile_globset(std::slice::from_ref(pat)) else {
                continue;
            };
            let mut matched_any = false;
            for f in files {
                if gs.is_match(&f.path) {
                    matched_any = true;
                    if seen_owners.insert(f.path.as_str()) {
                        owner_files.push(f);
                    }
                }
            }
            if !matched_any {
                findings.insert(CheckFinding {
                    severity: missing_sev,
                    rule: "canonical_owner_missing".to_string(),
                    message: format!(
                        "Officiell byggkloss '{}': ägarfil saknas för mönster '{pat}'",
                        cb.id
                    ),
                    path: Some(pat.clone()),
                    block_id: cb.block.clone(),
                });
            }
        }

        if !cb.owner_symbols.is_empty() {
            let mut available: BTreeSet<&str> = BTreeSet::new();
            for f in &owner_files {
                for s in &f.symbols {
                    available.insert(s.as_str());
                }
                for c in &f.contracts {
                    available.insert(c.name.as_str());
                    for m in &c.members {
                        available.insert(m.name.as_str());
                    }
                }
                for r in &f.reexports {
                    if let Some(name) = reexport_exported_name(r) {
                        available.insert(name);
                    }
                }
            }
            for sym in &cb.owner_symbols {
                if !available.contains(sym.as_str()) {
                    findings.insert(CheckFinding {
                        severity: missing_sev,
                        rule: "canonical_symbol_missing".to_string(),
                        message: format!(
                            "Officiell byggkloss '{}': ägarsymbol '{sym}' saknas i ägarfilerna.",
                            cb.id
                        ),
                        path: cb.owner_paths.first().cloned(),
                        block_id: cb.block.clone(),
                    });
                }
            }
        }

        let exclude = ExcludeMatcher::from_valid_patterns(&spec.meta.exclude_paths);
        let owner_glob = compile_globset(&cb.owner_paths).unwrap_or_else(|_| GlobSet::empty());
        let allow_glob = compile_globset(&cb.allow_paths).unwrap_or_else(|_| GlobSet::empty());
        let sev = match cb.severity {
            CanonicalSeverity::Block => Severity::Red,
            CanonicalSeverity::Ratchet | CanonicalSeverity::Warn => Severity::Yellow,
        };
        let owner_hint = format_owner_hint(&cb.owner_paths, &cb.owner_symbols);
        for f in files {
            if exclude.is_excluded(&f.path)
                || owner_glob.is_match(&f.path)
                || allow_glob.is_match(&f.path)
            {
                continue;
            }
            let lines: Vec<usize> = f
                .canonical_hits
                .iter()
                .filter(|h| h.canonical_id == cb.id)
                .map(|h| h.line)
                .collect();
            if lines.is_empty() {
                continue;
            }
            let count = lines.len();
            let hit_word = if count == 1 { "träff" } else { "träffar" };
            let line_list = format_line_list(&lines);
            findings.insert(CheckFinding {
                severity: sev,
                rule: "canonical_violation".to_string(),
                message: format!(
                    "Officiell byggkloss '{}': träff ({count} {hit_word}) på rad {line_list} — använd {owner_hint}",
                    cb.id
                ),
                path: Some(f.path.clone()),
                block_id: f.block_id.clone(),
            });
        }
    }
}

pub(super) fn compute_canonical_ratchet(
    base: &ArchitectureAnalysis,
    current: &ArchitectureAnalysis,
) -> Vec<CanonicalRatchetEntry> {
    if current.spec.canonical_blocks.is_empty() {
        return Vec::new();
    }
    let exclude = ExcludeMatcher::from_valid_patterns(&current.spec.meta.exclude_paths);
    let mut base_counts: BTreeMap<(&str, usize, &str), usize> = BTreeMap::new();
    for f in &base.files {
        for h in &f.canonical_hits {
            *base_counts
                .entry((h.canonical_id.as_str(), h.pattern_index, f.path.as_str()))
                .or_insert(0) += 1;
        }
    }

    let mut out = Vec::new();
    for cb in &current.spec.canonical_blocks {
        let owner_glob = compile_globset(&cb.owner_paths).unwrap_or_else(|_| GlobSet::empty());
        let allow_glob = compile_globset(&cb.allow_paths).unwrap_or_else(|_| GlobSet::empty());
        for f in &current.files {
            if exclude.is_excluded(&f.path)
                || owner_glob.is_match(&f.path)
                || allow_glob.is_match(&f.path)
            {
                continue;
            }
            let mut cur_by_pat: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            let mut current_count = 0usize;
            for h in &f.canonical_hits {
                if h.canonical_id == cb.id {
                    current_count += 1;
                    cur_by_pat.entry(h.pattern_index).or_default().push(h.line);
                }
            }
            if cur_by_pat.is_empty() {
                continue;
            }
            let base_count: usize = base_counts
                .iter()
                .filter(|((cid, _, path), _)| *cid == cb.id.as_str() && *path == f.path.as_str())
                .map(|(_, &cnt)| cnt)
                .sum();
            let mut delta = 0usize;
            let mut reg_lines = Vec::new();
            for (pat_idx, mut pat_lines) in cur_by_pat {
                let pat_base = base_counts
                    .get(&(cb.id.as_str(), pat_idx, f.path.as_str()))
                    .copied()
                    .unwrap_or(0);
                if pat_lines.len() > pat_base {
                    let added = pat_lines.len() - pat_base;
                    delta += added;
                    pat_lines.sort();
                    if pat_base == 0 {
                        reg_lines.extend(pat_lines);
                    } else {
                        let start = pat_lines.len().saturating_sub(added);
                        reg_lines.extend(pat_lines[start..].iter().copied());
                    }
                }
            }
            if delta == 0 {
                continue;
            }
            reg_lines.sort();
            reg_lines.dedup();
            reg_lines.truncate(MAX_DISPLAY_LINES);
            let message = if cb.message.is_empty() {
                cb.summary.clone()
            } else {
                cb.message.clone()
            };
            out.push(CanonicalRatchetEntry {
                canonical_id: cb.id.clone(),
                severity: cb.severity,
                path: f.path.clone(),
                base_count,
                current_count,
                delta,
                new_lines: reg_lines,
                owner_paths: cb.owner_paths.clone(),
                owner_symbols: cb.owner_symbols.clone(),
                message,
            });
        }
    }
    out.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.canonical_id.cmp(&b.canonical_id))
            .then_with(|| a.path.cmp(&b.path))
    });
    out
}

pub(super) fn find_canonical_matches(
    analysis: &ArchitectureAnalysis,
    needle: &str,
    zone_filter: Option<&str>,
) -> Vec<CanonicalFindMatch> {
    let mut matches = Vec::new();
    for cb in &analysis.spec.canonical_blocks {
        if let Some(zf) = zone_filter {
            let in_zone = cb.block.as_deref().is_some_and(|bid| {
                analysis
                    .spec
                    .blocks
                    .iter()
                    .any(|b| b.id == bid && b.zone == zf)
            });
            if !in_zone {
                continue;
            }
        }
        let mut best = 0u8;
        best = best.max(score_text(&cb.id, needle, 100, 88, 74));
        best = best.max(score_text(&cb.summary, needle, 72, 65, 55));
        best = best.max(score_text(&cb.message, needle, 62, 58, 48));
        if let Some(bid) = &cb.block {
            best = best.max(score_text(bid, needle, 82, 74, 62));
        }
        for sym in &cb.owner_symbols {
            best = best.max(score_text(sym, needle, 96, 84, 72));
        }
        for p in &cb.owner_paths {
            best = best.max(score_text(p, needle, 86, 76, 62));
        }
        if best > 0 {
            matches.push(CanonicalFindMatch {
                id: cb.id.clone(),
                summary: cb.summary.clone(),
                block: cb.block.clone(),
                owner_paths: cb.owner_paths.clone(),
                owner_symbols: cb.owner_symbols.clone(),
                severity: cb.severity,
                message: cb.message.clone(),
                score: best,
            });
        }
    }
    matches.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    matches
}

pub(super) fn collect_brief_canonical_blocks(
    analysis: &ArchitectureAnalysis,
    block_id: &str,
    dependencies: &[String],
) -> Vec<BriefCanonicalBlock> {
    let dep_set: BTreeSet<&str> = dependencies.iter().map(String::as_str).collect();
    let mut owners = Vec::new();
    let mut linked = Vec::new();
    let mut global_reuse = Vec::new();

    for cb in &analysis.spec.canonical_blocks {
        let item = |rel: &str| BriefCanonicalBlock {
            id: cb.id.clone(),
            relation: rel.to_string(),
            summary: cb.summary.clone(),
            owner_paths: cb.owner_paths.clone(),
            owner_symbols: cb.owner_symbols.clone(),
            severity: cb.severity,
            message: cb.message.clone(),
        };
        if cb.block.as_deref() == Some(block_id) {
            owners.push(item("owner"));
        } else if cb
            .block
            .as_deref()
            .is_some_and(|bid| dep_set.contains(bid))
        {
            linked.push(item("reuse"));
        } else if cb.block.is_none() {
            global_reuse.push(item("reuse"));
        }
    }

    owners.sort_by(|a, b| a.id.cmp(&b.id));
    linked.sort_by(|a, b| a.id.cmp(&b.id));
    global_reuse.sort_by(|a, b| a.id.cmp(&b.id));
    global_reuse.truncate(5);
    owners.extend(linked);
    owners.extend(global_reuse);
    owners
}

fn format_owner_hint(owner_paths: &[String], owner_symbols: &[String]) -> String {
    let p = owner_paths.join(", ");
    if owner_symbols.is_empty() {
        p
    } else {
        format!("{p} ({})", owner_symbols.join(", "))
    }
}

fn format_line_list(lines: &[usize]) -> String {
    let mut sorted = lines.to_vec();
    sorted.sort();
    sorted.dedup();
    if sorted.len() <= MAX_DISPLAY_LINES {
        return sorted
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ");
    }
    let shown: Vec<String> = sorted
        .iter()
        .take(MAX_DISPLAY_LINES)
        .map(usize::to_string)
        .collect();
    format!("{} (+{})", shown.join(", "), sorted.len() - MAX_DISPLAY_LINES)
}
