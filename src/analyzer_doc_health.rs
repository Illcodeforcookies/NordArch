use super::analyzer_matcher::BlockMatcher;
use crate::schema::{
    normalize_rel_path, strip_utf8_bom, ArchSpec, CheckFinding, ObservedDoc, ObservedFile, Severity,
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_STALE_REFS_PER_DOC: usize = 5;

pub fn parse_learning_bullets(markdown: &str) -> Vec<String> {
    let clean = strip_utf8_bom(markdown);
    let mut out = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut in_fence = false;

    for line in clean.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let bullet = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("-\t"))
            .or_else(|| trimmed.strip_prefix("*\t"));
        if let Some(raw_text) = bullet {
            let item = raw_text.trim();
            if item.is_empty() {
                continue;
            }
            let key = item.to_lowercase();
            if seen.insert(key) {
                out.push(item.to_string());
            }
        }
    }
    out
}

pub fn default_learning_doc_path(block_id: &str) -> String {
    format!("docs/learnings/{}.md", block_id.trim())
}

pub fn check_doc_health(
    spec: &ArchSpec,
    files: &[ObservedFile],
    observed_docs: &[ObservedDoc],
    unindexed_docs: &[String],
    findings: &mut BTreeSet<CheckFinding>,
) {
    let exclude = super::analyzer_matcher::ExcludeMatcher::from_valid_patterns(&spec.meta.exclude_paths);
    let indexed_docs: BTreeSet<String> = spec
        .docs
        .iter()
        .map(|d| normalize_rel_path(&d.path))
        .collect();

    for raw_p in unindexed_docs {
        let p = normalize_rel_path(raw_p);
        if p.is_empty() || p == "." || indexed_docs.contains(&p) || exclude.is_excluded(&p) {
            continue;
        }
        findings.insert(CheckFinding {
            severity: Severity::Yellow,
            rule: "orphan_doc".to_string(),
            message: format!("Föräldralöst dokument utanför docs[] i arch.json: {p}"),
            path: Some(p),
            block_id: None,
        });
    }

    let existing_files: BTreeSet<String> = files
        .iter()
        .map(|f| normalize_rel_path(&f.path))
        .collect();
    let norm_roots: Vec<String> = spec
        .meta
        .roots
        .iter()
        .map(|r| normalize_rel_path(r))
        .collect();
    let doc_blocks: BTreeMap<String, Option<String>> = spec
        .docs
        .iter()
        .map(|d| (normalize_rel_path(&d.path), d.blocks.first().cloned()))
        .collect();
    let glob_dirs = collect_block_glob_dirs(spec);
    let matcher = BlockMatcher::new(spec).ok();

    for doc in observed_docs {
        if !doc.exists || doc.mentioned_paths.is_empty() {
            continue;
        }
        let doc_path = normalize_rel_path(&doc.path);
        let doc_block = doc_blocks.get(&doc_path).cloned().flatten();
        let mut stale_count = 0usize;
        let mut seen_refs: BTreeSet<String> = BTreeSet::new();

        for raw_mp in &doc.mentioned_paths {
            if stale_count >= MAX_STALE_REFS_PER_DOC {
                break;
            }
            let mp = normalize_rel_path(raw_mp);
            if mp.is_empty() || mp == "." || !seen_refs.insert(mp.clone()) {
                continue;
            }
            if !starts_with_any_root(&mp, &norm_roots) {
                continue;
            }
            if exclude.is_excluded(&mp) || exclude.is_excluded_dir(&mp) {
                continue;
            }
            if existing_files.contains(&mp)
                || is_directory_ref(raw_mp, &mp, &existing_files, &glob_dirs)
            {
                continue;
            }
            let matched_block = doc_block
                .clone()
                .or_else(|| matcher.as_ref().and_then(|m| m.match_path(&mp)));
            findings.insert(CheckFinding {
                severity: Severity::Yellow,
                rule: "stale_doc_ref".to_string(),
                message: format!("Dokument '{doc_path}' refererar till saknad fil: {mp}"),
                path: Some(doc_path.clone()),
                block_id: matched_block,
            });
            stale_count += 1;
        }
    }
}

fn starts_with_any_root(norm_path: &str, norm_roots: &[String]) -> bool {
    for root in norm_roots {
        if root == "." {
            if !norm_path.starts_with("docs/")
                && !norm_path.starts_with("tests/")
                && !norm_path.starts_with("__tests__/")
            {
                return true;
            }
        } else if norm_path == root.as_str()
            || norm_path
                .strip_prefix(root.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        {
            return true;
        }
    }
    false
}

fn collect_block_glob_dirs(spec: &ArchSpec) -> BTreeSet<String> {
    let mut dirs = BTreeSet::new();
    for block in &spec.blocks {
        for pat in &block.paths {
            let norm = normalize_rel_path(pat);
            let mut prefix_parts = Vec::new();
            let mut has_glob = false;
            for seg in norm.split('/') {
                if seg.contains('*') || seg.contains('?') || seg.contains('[') {
                    has_glob = true;
                    break;
                }
                prefix_parts.push(seg);
            }
            if has_glob && !prefix_parts.is_empty() {
                dirs.insert(prefix_parts.join("/"));
            }
        }
    }
    dirs
}

fn is_directory_ref(
    raw_mp: &str,
    norm_mp: &str,
    existing_files: &BTreeSet<String>,
    glob_dirs: &BTreeSet<String>,
) -> bool {
    if glob_dirs.contains(norm_mp) {
        return true;
    }
    let dir_prefix = format!("{norm_mp}/");
    if existing_files.iter().any(|ef| ef.starts_with(&dir_prefix)) {
        return true;
    }
    raw_mp.trim().ends_with('/')
        && glob_dirs
            .iter()
            .any(|gd| gd == norm_mp || gd.starts_with(&dir_prefix))
}
