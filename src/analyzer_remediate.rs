use super::analyzer_cycle_cut::compute_cycle_cuts;
use super::analyzer_types::ArchitectureAnalysis;
use crate::schema::{localize_finding_msg, tr, CheckFinding, Lang};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemediationStep {
    pub order: usize,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_key: Option<String>,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_key: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub i18n_args: BTreeMap<String, String>,
    pub impact_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    pub prompt_sv: String,
    pub prompt_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemediationPlanReport {
    pub total_findings: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<RemediationStep>,
}

struct RankedStep {
    rank: u8,
    tie_score: usize,
    step: RemediationStep,
}

pub fn compute_remediation_plan(
    analysis: &ArchitectureAnalysis,
    max_steps: usize,
) -> RemediationPlanReport {
    compute_remediation_plan_lang(analysis, max_steps, Lang::En)
}

pub fn compute_remediation_plan_lang(
    analysis: &ArchitectureAnalysis,
    max_steps: usize,
    lang: Lang,
) -> RemediationPlanReport {
    let total_findings = analysis.report.findings.len();
    if max_steps == 0 || (total_findings == 0 && analysis.cycles.is_empty()) {
        return RemediationPlanReport {
            total_findings,
            steps: Vec::new(),
        };
    }

    let caller_counts = count_block_callers(analysis);
    let file_lines: BTreeMap<&str, usize> = analysis
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.lines))
        .collect();

    let mut ranked: Vec<RankedStep> = Vec::new();

    for finding in &analysis.report.findings {
        if finding.rule == "cycle" {
            continue;
        }
        if let Some(item) = step_from_finding(finding, &caller_counts, &file_lines, lang) {
            ranked.push(item);
        }
    }

    if !analysis.spec.rules.allow_cycles {
        for advice in compute_cycle_cuts(analysis) {
            let cut = &advice.best_cut;
            let mut files = vec![cut.from.clone()];
            if cut.to != cut.from {
                files.push(cut.to.clone());
            }
            let syms = if cut.sample_symbols.is_empty() {
                String::new()
            } else {
                format!(" ({})", cut.sample_symbols.join(", "))
            };
            let cycle_str = advice.cycle.join(" -> ");
            let refs_str = cut.ref_count.to_string();
            let args_ref: &[(&str, &str)] = &[
                ("from", &cut.from),
                ("to", &cut.to),
                ("refs", &refs_str),
                ("syms", &syms),
                ("cycle", &cycle_str),
            ];
            let i18n_args: BTreeMap<String, String> = args_ref
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect();
            let block_id = cut.from_block.clone();
            ranked.push(RankedStep {
                rank: 20,
                tie_score: cut.score,
                step: RemediationStep {
                    order: 0,
                    kind: "cycle_cut".to_string(),
                    block_id,
                    title: tr(lang, "remediate.cycle_cut.title", args_ref),
                    title_key: Some("remediate.cycle_cut.title".to_string()),
                    detail: tr(lang, "remediate.cycle_cut.detail", args_ref),
                    detail_key: Some("remediate.cycle_cut.detail".to_string()),
                    i18n_args,
                    impact_count: cut.ref_count,
                    files,
                    prompt_sv: tr(Lang::Sv, "remediate.cycle_cut.prompt", args_ref),
                    prompt_en: tr(Lang::En, "remediate.cycle_cut.prompt", args_ref),
                },
            });
        }
    }

    ranked.sort_by(|a, b| {
        (
            a.rank,
            a.tie_score,
            a.step.impact_count,
            &a.step.block_id,
            &a.step.files,
            &a.step.title,
        )
            .cmp(&(
                b.rank,
                b.tie_score,
                b.step.impact_count,
                &b.step.block_id,
                &b.step.files,
                &b.step.title,
            ))
    });

    let steps: Vec<RemediationStep> = ranked
        .into_iter()
        .take(max_steps)
        .enumerate()
        .map(|(idx, mut item)| {
            item.step.order = idx + 1;
            item.step
        })
        .collect();

    RemediationPlanReport {
        total_findings,
        steps,
    }
}

fn count_block_callers(analysis: &ArchitectureAnalysis) -> BTreeMap<&str, usize> {
    let mut callers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for edge in &analysis.block_edges {
        if edge.from != edge.to {
            callers
                .entry(edge.to.as_str())
                .or_default()
                .insert(edge.from.as_str());
        }
    }
    callers.into_iter().map(|(k, v)| (k, v.len())).collect()
}

fn step_from_finding(
    finding: &CheckFinding,
    caller_counts: &BTreeMap<&str, usize>,
    file_lines: &BTreeMap<&str, usize>,
    lang: Lang,
) -> Option<RankedStep> {
    let files: Vec<String> = finding.path.iter().cloned().collect();
    let target = finding
        .path
        .as_deref()
        .or(finding.block_id.as_deref())
        .unwrap_or("-");
    let impact_count = finding
        .block_id
        .as_deref()
        .and_then(|bid| caller_counts.get(bid).copied())
        .unwrap_or(0);

    let (rank, tie_score, kind) = match finding.rule.as_str() {
        "facade_bypass" => (10, impact_count, "facade_bypass"),
        "zone_dep" => (11, impact_count, "zone_dep"),
        "forbid_tag_dep" => (12, impact_count, "forbid_tag_dep"),
        "unsafe_sql" => (30, impact_count, "unsafe_sql"),
        "sql_boundary" => (31, impact_count, "sql_boundary"),
        "pure_global_state" => (32, impact_count, "pure_global_state"),
        "pure_env_state" => (33, impact_count, "pure_env_state"),
        "file_lines_limit" => {
            let lines = finding
                .path
                .as_deref()
                .and_then(|p| file_lines.get(p).copied())
                .unwrap_or(usize::MAX);
            (40, lines, "file_lines_limit")
        }
        "rejected_drift" => (50, impact_count, "rejected_drift"),
        "unmapped_file" => (51, impact_count, "unmapped_file"),
        _ => return None,
    };

    let detail_sv = localize_finding_msg(Lang::Sv, &finding.rule, &finding.message);
    let detail_en = localize_finding_msg(Lang::En, &finding.rule, &finding.message);
    let detail = if lang == Lang::Sv {
        detail_sv.clone()
    } else {
        detail_en.clone()
    };
    let title_key = format!("remediate.{kind}.title");
    let prompt_key = format!("remediate.{kind}.prompt");
    let args_sv: &[(&str, &str)] = &[("target", target), ("detail", &detail_sv)];
    let args_en: &[(&str, &str)] = &[("target", target), ("detail", &detail_en)];
    let mut i18n_args = BTreeMap::new();
    i18n_args.insert("target".to_string(), target.to_string());
    i18n_args.insert("detail".to_string(), detail.clone());

    Some(RankedStep {
        rank,
        tie_score,
        step: RemediationStep {
            order: 0,
            kind: kind.to_string(),
            block_id: finding.block_id.clone(),
            title: tr(lang, &title_key, &[("target", target), ("detail", &detail)]),
            title_key: Some(title_key),
            detail,
            detail_key: None,
            i18n_args,
            impact_count,
            files,
            prompt_sv: tr(Lang::Sv, &prompt_key, args_sv),
            prompt_en: tr(Lang::En, &prompt_key, args_en),
        },
    })
}
