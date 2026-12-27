use super::analyzer_matcher::{BlockMatcher, ExcludeMatcher};
use super::analyzer_review::{ContractChangeImpact, ReviewReport};
use super::analyzer_types::ArchitectureAnalysis;
use crate::schema::{normalize_rel_path, MissionSpec, Severity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissionCheckReport {
    pub ok: bool,
    pub verdict: String,
    pub mission_id: String,
    pub title: String,
    pub allowed_blocks: Vec<String>,
    pub changed_files: Vec<String>,
    pub out_of_scope_files: Vec<String>,
    pub breaking_contracts: Vec<String>,
    pub new_red_findings: Vec<String>,
    pub new_edges_out: Vec<String>,
}

pub fn evaluate_mission_check(
    mission: &MissionSpec,
    analysis: &ArchitectureAnalysis,
    changed_files: &[String],
    review: Option<&ReviewReport>,
) -> MissionCheckReport {
    let norm_mission = mission.normalized();
    let allowed_blocks: Vec<String> = norm_mission.allowed_blocks.clone();
    let allowed_set: BTreeSet<&str> = allowed_blocks.iter().map(String::as_str).collect();
    let allow_all_paths = norm_mission
        .allowed_paths
        .iter()
        .any(|p| p == "**" || p == ".");
    let path_matcher = ExcludeMatcher::from_valid_patterns(&norm_mission.allowed_paths);
    let block_matcher = BlockMatcher::new(&analysis.spec).ok();
    let file_blocks: BTreeMap<&str, &str> = analysis
        .files
        .iter()
        .filter_map(|f| f.block_id.as_deref().map(|bid| (f.path.as_str(), bid)))
        .collect();

    let mut normalized_changed: BTreeSet<String> = BTreeSet::new();
    for raw in changed_files {
        let norm = normalize_rel_path(raw);
        if norm.is_empty() || norm == "." {
            continue;
        }
        normalized_changed.insert(norm);
    }

    let mut out_of_scope_files: Vec<String> = Vec::new();
    for path in &normalized_changed {
        if is_internal_meta_path(path) || is_mission_test_path(path) {
            continue;
        }
        if allow_all_paths || path_matcher.is_excluded(path) {
            continue;
        }
        let matched_block = block_matcher
            .as_ref()
            .and_then(|m| m.match_path(path))
            .or_else(|| file_blocks.get(path.as_str()).map(|s| (*s).to_string()));
        if matched_block
            .as_deref()
            .is_some_and(|bid| allowed_set.contains(bid))
        {
            continue;
        }
        out_of_scope_files.push(path.clone());
    }

    let mut breaking_set: BTreeSet<String> = BTreeSet::new();
    let mut red_set: BTreeSet<String> = BTreeSet::new();
    let mut edges_out_set: BTreeSet<String> = BTreeSet::new();

    if let Some(rev) = review {
        if norm_mission.forbid_breaking_contracts {
            for c in &rev.contract_changes {
                if c.impact == ContractChangeImpact::Breaking {
                    let label = match c.member.as_deref() {
                        Some(m) => format!("{}:{}.{m} ({})", c.block_id, c.symbol, c.path),
                        None => format!("{}:{} ({})", c.block_id, c.symbol, c.path),
                    };
                    breaking_set.insert(label);
                }
            }
        }
        if norm_mission.forbid_new_red {
            for f in &rev.diff.findings_added {
                if f.severity == Severity::Red {
                    let loc = f
                        .path
                        .as_deref()
                        .or(f.block_id.as_deref())
                        .unwrap_or("-");
                    red_set.insert(format!("[{}] {loc}: {}", f.rule, f.message));
                }
            }
        }
        if norm_mission.forbid_new_edges_out {
            for edge in &rev.diff.edges_added {
                if edge.from == edge.to {
                    continue;
                }
                let is_out = if allowed_set.is_empty() {
                    true
                } else {
                    allowed_set.contains(edge.from.as_str())
                        && !allowed_set.contains(edge.to.as_str())
                };
                if is_out {
                    edges_out_set.insert(format!("{} -> {}", edge.from, edge.to));
                }
            }
        }
    }

    let breaking_contracts: Vec<String> = breaking_set.into_iter().collect();
    let new_red_findings: Vec<String> = red_set.into_iter().collect();
    let new_edges_out: Vec<String> = edges_out_set.into_iter().collect();
    let ok = out_of_scope_files.is_empty()
        && breaking_contracts.is_empty()
        && new_red_findings.is_empty()
        && new_edges_out.is_empty();
    let verdict = if ok { "ok" } else { "blocked" }.to_string();

    MissionCheckReport {
        ok,
        verdict,
        mission_id: norm_mission.id,
        title: norm_mission.title,
        allowed_blocks,
        changed_files: normalized_changed.into_iter().collect(),
        out_of_scope_files,
        breaking_contracts,
        new_red_findings,
        new_edges_out,
    }
}

fn is_internal_meta_path(norm_rel: &str) -> bool {
    norm_rel == ".nordarch" || norm_rel.starts_with(".nordarch/")
}

fn is_mission_test_path(norm_rel: &str) -> bool {
    let lower = norm_rel.to_ascii_lowercase();
    if lower.starts_with("tests/")
        || lower.contains("/tests/")
        || lower.starts_with("__tests__/")
        || lower.contains("/__tests__/")
    {
        return true;
    }
    let parts: Vec<&str> = norm_rel.split('/').collect();
    if parts.len() > 1
        && parts[..parts.len() - 1].iter().any(|seg| {
            let s = seg.to_ascii_lowercase();
            s.ends_with(".tests") || s.ends_with(".test")
        })
    {
        return true;
    }
    let Some(fname) = parts.last() else {
        return false;
    };
    let fl = fname.to_ascii_lowercase();
    if fl.ends_with("_tests.rs") || fl.ends_with("_test.rs") {
        return true;
    }
    if (fl.starts_with("test_") || fl.ends_with("_test.py")) && fl.ends_with(".py") {
        return true;
    }
    if fname.ends_with("Tests.cs")
        || fname.ends_with("Test.cs")
        || fl.ends_with(".tests.cs")
        || fl.ends_with(".test.cs")
    {
        return true;
    }
    for ext in [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"] {
        if let Some(stem) = fl.strip_suffix(ext) {
            if stem.ends_with(".test") || stem.ends_with(".spec") {
                return true;
            }
        }
    }
    false
}
