use super::analyzer_types::{ArchitectureAnalysis, DocFindMatch, FocusDoc, UiDoc};
use crate::schema::{normalize_rel_path, ArchSpec, CheckFinding, ObservedDoc, Severity};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn check_missing_docs(
    spec: &ArchSpec,
    observed_docs: &[ObservedDoc],
    strict: bool,
    findings: &mut BTreeSet<CheckFinding>,
) {
    if spec.docs.is_empty() || observed_docs.is_empty() {
        return;
    }
    let obs_map: BTreeMap<String, &ObservedDoc> = observed_docs
        .iter()
        .map(|d| (normalize_rel_path(&d.path), d))
        .collect();
    let sev = if strict { Severity::Red } else { Severity::Yellow };

    for doc in &spec.docs {
        let norm = normalize_rel_path(&doc.path);
        let exists = obs_map.get(&norm).is_some_and(|d| d.exists);
        if !exists {
            findings.insert(CheckFinding {
                severity: sev,
                rule: "missing_doc".to_string(),
                message: format!("Dokument '{}' saknas på disk: {}", doc.title, norm),
                path: Some(norm),
                block_id: doc.blocks.first().cloned(),
            });
        }
    }
}

pub(super) fn find_doc_matches(
    analysis: &ArchitectureAnalysis,
    needle: &str,
    zone_filter: Option<&str>,
) -> Vec<DocFindMatch> {
    let obs_map: BTreeMap<&str, &ObservedDoc> = analysis
        .docs
        .iter()
        .map(|d| (d.path.as_str(), d))
        .collect();
    let block_zone: BTreeMap<&str, &str> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b.zone.as_str()))
        .collect();

    let mut out = Vec::new();
    for doc in &analysis.spec.docs {
        if let Some(zf) = zone_filter {
            let in_zone = doc
                .blocks
                .iter()
                .any(|bid| block_zone.get(bid.as_str()).copied() == Some(zf));
            if !in_zone {
                continue;
            }
        }

        let obs = obs_map.get(doc.path.as_str()).copied();
        let mut best_score = 0u8;
        best_score = best_score.max(score_doc_text(&doc.id, needle, 100, 88, 72));
        best_score = best_score.max(score_doc_text(&doc.title, needle, 95, 84, 70));
        best_score = best_score.max(score_doc_text(&doc.path, needle, 90, 78, 65));
        best_score = best_score.max(score_doc_text(&doc.summary, needle, 68, 62, 54));
        for tag in &doc.tags {
            best_score = best_score.max(score_doc_text(tag, needle, 76, 66, 56));
        }
        for bid in &doc.blocks {
            best_score = best_score.max(score_doc_text(bid, needle, 80, 70, 58));
        }

        let mut hit_headings = Vec::new();
        if let Some(od) = obs {
            for h in &od.headings {
                let sc = score_doc_text(h, needle, 88, 76, 64);
                if sc > 0 {
                    best_score = best_score.max(sc);
                    hit_headings.push(h.clone());
                }
            }
        }

        if best_score > 0 {
            let headings = if !hit_headings.is_empty() {
                hit_headings
            } else {
                obs.map(|d| d.headings.iter().take(4).cloned().collect())
                    .unwrap_or_default()
            };
            out.push(DocFindMatch {
                doc_id: doc.id.clone(),
                path: doc.path.clone(),
                title: doc.title.clone(),
                summary: doc.summary.clone(),
                blocks: doc.blocks.clone(),
                headings,
                exists: obs.is_none_or(|d| d.exists),
                score: best_score,
            });
        }
    }

    out.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.doc_id.cmp(&b.doc_id))
    });
    out
}

pub(super) fn collect_focus_docs(analysis: &ArchitectureAnalysis, block_id: &str) -> Vec<FocusDoc> {
    let obs_map: BTreeMap<&str, &ObservedDoc> = analysis
        .docs
        .iter()
        .map(|d| (d.path.as_str(), d))
        .collect();
    let mut out = Vec::new();
    for doc in &analysis.spec.docs {
        if doc.blocks.iter().any(|b| b == block_id) {
            let exists = obs_map.get(doc.path.as_str()).is_none_or(|d| d.exists);
            out.push(FocusDoc {
                id: doc.id.clone(),
                path: doc.path.clone(),
                title: doc.title.clone(),
                summary: doc.summary.clone(),
                exists,
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub(super) fn build_ui_docs(analysis: &ArchitectureAnalysis) -> Vec<UiDoc> {
    let obs_map: BTreeMap<&str, &ObservedDoc> = analysis
        .docs
        .iter()
        .map(|d| (d.path.as_str(), d))
        .collect();
    let mut out: Vec<UiDoc> = analysis
        .spec
        .docs
        .iter()
        .map(|doc| {
            let obs = obs_map.get(doc.path.as_str()).copied();
            UiDoc {
                id: doc.id.clone(),
                path: doc.path.clone(),
                title: doc.title.clone(),
                summary: doc.summary.clone(),
                blocks: doc.blocks.clone(),
                tags: doc.tags.clone(),
                headings: obs.map(|d| d.headings.clone()).unwrap_or_default(),
                lines: obs.map_or(0, |d| d.lines),
                exists: obs.is_none_or(|d| d.exists),
            }
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn score_doc_text(haystack: &str, needle: &str, exact: u8, prefix: u8, contains: u8) -> u8 {
    let lower = haystack.to_lowercase();
    if lower == needle {
        exact
    } else if lower.starts_with(needle) {
        prefix
    } else if lower.contains(needle) {
        contains
    } else {
        0
    }
}
