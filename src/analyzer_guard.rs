use super::analyzer_guard_strip::{detect_guard_language, sanitize_source};
use super::analyzer_matcher::ExcludeMatcher;
use super::analyzer_types::AnalyzerError;
use crate::schema::{
    normalize_rel_path, ArchSpec, CanonicalBlockSpec, CanonicalHit, CanonicalSeverity,
    ForbidPatternSpec, LineIndex,
};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use regex_automata::meta::Regex;
use regex_automata::Input;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) const MAX_DISPLAY_LINES: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuardViolation {
    pub canonical_id: String,
    pub severity: CanonicalSeverity,
    pub blocking: bool,
    pub path: String,
    pub pattern: String,
    pub old_count: usize,
    pub new_count: usize,
    pub added_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_lines: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_symbols: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuardReport {
    pub project: String,
    pub blocked: bool,
    pub checked_files: usize,
    pub blocking_count: usize,
    pub warning_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub violations: Vec<GuardViolation>,
}

struct CompiledCanonicalBlock {
    spec: CanonicalBlockSpec,
    owner_glob: GlobSet,
    allow_glob: GlobSet,
    patterns: Vec<(ForbidPatternSpec, Regex)>,
}

pub struct CanonicalCompiledRules {
    exclude: ExcludeMatcher,
    blocks: Vec<CompiledCanonicalBlock>,
}

impl CanonicalCompiledRules {
    pub fn new(spec: &ArchSpec) -> Result<Self, AnalyzerError> {
        Self::from_blocks(&spec.canonical_blocks, &spec.meta.exclude_paths)
    }

    pub fn from_blocks(
        blocks: &[CanonicalBlockSpec],
        exclude_paths: &[String],
    ) -> Result<Self, AnalyzerError> {
        let exclude = ExcludeMatcher::from_valid_patterns(exclude_paths);
        let mut compiled = Vec::with_capacity(blocks.len());
        for cb in blocks {
            let owner_glob = compile_globset(&cb.owner_paths)?;
            let allow_glob = compile_globset(&cb.allow_paths)?;
            let mut patterns = Vec::with_capacity(cb.forbid_patterns.len());
            for pat in &cb.forbid_patterns {
                let rx = Regex::new(pat.regex.trim()).map_err(|e| {
                    AnalyzerError::new(format!(
                        "Ogiltig regex i canonical_blocks '{}': {e}",
                        cb.id
                    ))
                })?;
                patterns.push((pat.clone(), rx));
            }
            compiled.push(CompiledCanonicalBlock {
                spec: cb.clone(),
                owner_glob,
                allow_glob,
                patterns,
            });
        }
        Ok(Self {
            exclude,
            blocks: compiled,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn scan_file_source(
        &self,
        rel_path: &str,
        language: Option<&str>,
        source: &str,
    ) -> Vec<CanonicalHit> {
        if self.blocks.is_empty() || source.is_empty() {
            return Vec::new();
        }
        let norm_path = normalize_rel_path(rel_path);
        if self.exclude.is_excluded(&norm_path) {
            return Vec::new();
        }
        let applicable: Vec<&CompiledCanonicalBlock> = self
            .blocks
            .iter()
            .filter(|cb| {
                !cb.patterns.is_empty()
                    && !cb.owner_glob.is_match(&norm_path)
                    && !cb.allow_glob.is_match(&norm_path)
            })
            .collect();
        if applicable.is_empty() {
            return Vec::new();
        }

        let effective_lang = language.or_else(|| detect_guard_language(&norm_path));
        let line_index = LineIndex::from_source(source);
        let mut sanitized_cache: [Option<String>; 4] = [None, None, None, None];
        let mut hits = Vec::new();

        for cb in applicable {
            for (pat_idx, (pat, rx)) in cb.patterns.iter().enumerate() {
                let cache_slot = (usize::from(pat.strip_comments) << 1)
                    | usize::from(pat.strip_strings);
                let text = if !pat.strip_comments && !pat.strip_strings {
                    source
                } else {
                    if sanitized_cache[cache_slot].is_none() {
                        sanitized_cache[cache_slot] = Some(sanitize_source(
                            effective_lang,
                            source,
                            pat.strip_comments,
                            pat.strip_strings,
                        ));
                    }
                    sanitized_cache[cache_slot].as_deref().unwrap_or(source)
                };

                let mut pos = 0usize;
                while pos <= text.len() {
                    let input = Input::new(text).span(pos..text.len());
                    let Some(m) = rx.find(input) else {
                        break;
                    };
                    let line = line_index.line_of_byte(m.start());
                    hits.push(CanonicalHit {
                        canonical_id: cb.spec.id.clone(),
                        pattern_index: pat_idx,
                        line,
                    });
                    if m.end() > pos {
                        pos = m.end();
                    } else if pos < text.len() {
                        let ch_len = text[pos..].chars().next().map_or(1, char::len_utf8);
                        pos += ch_len;
                    } else {
                        break;
                    }
                }
            }
        }

        hits.sort_by(|a, b| {
            (&a.canonical_id, a.line, a.pattern_index)
                .cmp(&(&b.canonical_id, b.line, b.pattern_index))
        });
        hits
    }

    fn block_by_id(&self, id: &str) -> Option<&CompiledCanonicalBlock> {
        self.blocks.iter().find(|b| b.spec.id == id)
    }
}

pub fn evaluate_guard_file_delta(
    project: &str,
    compiled: &CanonicalCompiledRules,
    rel_path: &str,
    old_source: &str,
    new_source: &str,
    strict: bool,
) -> GuardReport {
    evaluate_guard_batch_deltas(
        project,
        compiled,
        &[(rel_path.to_string(), old_source.to_string(), new_source.to_string())],
        strict,
    )
}

pub fn evaluate_guard_batch_deltas(
    project: &str,
    compiled: &CanonicalCompiledRules,
    files: &[(String, String, String)],
    strict: bool,
) -> GuardReport {
    let mut violations = Vec::new();
    for (rel_path, old_source, new_source) in files {
        let norm_path = normalize_rel_path(rel_path);
        let lang = detect_guard_language(&norm_path);
        let old_hits = compiled.scan_file_source(&norm_path, lang, old_source);
        let new_hits = compiled.scan_file_source(&norm_path, lang, new_source);
        if new_hits.is_empty() {
            continue;
        }
        let mut old_by_pat: BTreeMap<(&str, usize), Vec<usize>> = BTreeMap::new();
        for h in &old_hits {
            old_by_pat
                .entry((h.canonical_id.as_str(), h.pattern_index))
                .or_default()
                .push(h.line);
        }
        let mut new_by_pat: BTreeMap<(&str, usize), Vec<usize>> = BTreeMap::new();
        for h in &new_hits {
            new_by_pat
                .entry((h.canonical_id.as_str(), h.pattern_index))
                .or_default()
                .push(h.line);
        }
        let old_lines: Vec<&str> = old_source.lines().collect();
        let cur_lines: Vec<&str> = new_source.lines().collect();

        for ((cid, pat_idx), cur_hit_lines) in new_by_pat {
            let old_hit_lines = old_by_pat
                .get(&(cid, pat_idx))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if cur_hit_lines.len() <= old_hit_lines.len() {
                continue;
            }
            let Some(cb) = compiled.block_by_id(cid) else {
                continue;
            };
            let added_count = cur_hit_lines.len() - old_hit_lines.len();
            let added_lines =
                pick_new_lines(&old_lines, old_hit_lines, &cur_lines, &cur_hit_lines, added_count);
            let blocking = match cb.spec.severity {
                CanonicalSeverity::Block | CanonicalSeverity::Ratchet => true,
                CanonicalSeverity::Warn => strict,
            };
            let pattern = cb
                .spec
                .forbid_patterns
                .get(pat_idx)
                .map(|p| p.regex.clone())
                .unwrap_or_default();
            let message = if cb.spec.message.is_empty() {
                cb.spec.summary.clone()
            } else {
                cb.spec.message.clone()
            };
            violations.push(GuardViolation {
                canonical_id: cb.spec.id.clone(),
                severity: cb.spec.severity,
                blocking,
                path: norm_path.clone(),
                pattern,
                old_count: old_hit_lines.len(),
                new_count: cur_hit_lines.len(),
                added_count,
                new_lines: added_lines,
                owner_paths: cb.spec.owner_paths.clone(),
                owner_symbols: cb.spec.owner_symbols.clone(),
                message,
            });
        }
    }

    violations.sort_by(|a, b| {
        b.blocking
            .cmp(&a.blocking)
            .then_with(|| a.canonical_id.cmp(&b.canonical_id))
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.new_lines.cmp(&b.new_lines))
    });
    let blocking_count = violations.iter().filter(|v| v.blocking).count();
    let warning_count = violations.len().saturating_sub(blocking_count);
    GuardReport {
        project: project.to_string(),
        blocked: blocking_count > 0,
        checked_files: files.len(),
        blocking_count,
        warning_count,
        violations,
    }
}

fn pick_new_lines(
    old_lines: &[&str],
    old_hit_lines: &[usize],
    cur_lines: &[&str],
    cur_hit_lines: &[usize],
    added_count: usize,
) -> Vec<usize> {
    let mut old_text_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for &ln in old_hit_lines {
        let txt = old_lines
            .get(ln.saturating_sub(1))
            .copied()
            .unwrap_or("")
            .trim();
        *old_text_counts.entry(txt).or_insert(0) += 1;
    }
    let mut new_lines = Vec::new();
    for &ln in cur_hit_lines {
        let txt = cur_lines
            .get(ln.saturating_sub(1))
            .copied()
            .unwrap_or("")
            .trim();
        if let Some(cnt) = old_text_counts.get_mut(txt) {
            if *cnt > 0 {
                *cnt -= 1;
                continue;
            }
        }
        new_lines.push(ln);
    }
    if new_lines.len() < added_count {
        for &ln in cur_hit_lines.iter().rev() {
            if !new_lines.contains(&ln) {
                new_lines.push(ln);
            }
            if new_lines.len() >= added_count {
                break;
            }
        }
    }
    new_lines.sort();
    new_lines.dedup();
    new_lines.truncate(added_count.min(MAX_DISPLAY_LINES));
    new_lines
}

pub(super) fn compile_globset(patterns: &[String]) -> Result<GlobSet, AnalyzerError> {
    let mut builder = GlobSetBuilder::new();
    for raw in patterns {
        let norm = normalize_rel_path(raw);
        let glob = GlobBuilder::new(&norm)
            .literal_separator(true)
            .build()
            .map_err(|e| AnalyzerError::new(format!("Ogiltigt globmönster '{raw}': {e}")))?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|e| AnalyzerError::new(format!("Kunde inte kompilera globset: {e}")))
}
