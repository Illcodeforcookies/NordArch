use super::analyzer_api::compute_block_contracts_bundle;
use super::analyzer_cycle_cut::cycle_cuts_for_block;
use super::analyzer_lenses::{compute_matrix_report, MatrixCellStatus};
use super::analyzer_path::compute_impact;
use super::analyzer_query::compute_focus;
use super::analyzer_tests_map::compute_block_tests;
use super::analyzer_types::{
    AnalyzerError, ArchitectureAnalysis, BlockTestLink, CycleCutAdvice, FocusDoc, FocusFile,
};
use crate::schema::{BlockStatus, CheckFinding, ObservedTestFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_NEIGHBOR_CONTRACTS: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BriefNeighborContracts {
    pub block_id: String,
    pub relation: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BriefMatrixItem {
    pub matrix_id: String,
    pub row: String,
    pub col: String,
    pub expect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    pub is_gap: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BriefReport {
    pub target: String,
    pub block_id: String,
    pub zone_id: String,
    pub layer: u32,
    pub status: BlockStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<String>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_zone_deps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbid_rules: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FocusFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_contracts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neighbor_contracts: Vec<BriefNeighborContracts>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<FocusDoc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub learnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<CheckFinding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cycle_cuts: Vec<CycleCutAdvice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matrix_items: Vec<BriefMatrixItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<BlockTestLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub impact_blocks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canonical_blocks: Vec<super::analyzer_guard_rules::BriefCanonicalBlock>,
}

pub fn compute_brief_report(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    target: &str,
) -> Result<BriefReport, AnalyzerError> {
    let focus = compute_focus(analysis, target, Some(1))?;
    let bundle = compute_block_contracts_bundle(analysis, &focus.block_id, true)?;
    let impact = compute_impact(analysis, &focus.block_id, None)?;
    let mut tests_map = compute_block_tests(analysis, test_files);
    let tests = tests_map.remove(&focus.block_id).unwrap_or_default();
    let cycle_cuts = cycle_cuts_for_block(analysis, &focus.block_id);

    let allowed_zone_deps = analysis
        .spec
        .zones
        .iter()
        .find(|z| z.id == focus.zone_id)
        .map(|z| z.allowed_deps.clone())
        .unwrap_or_default();

    let forbid_rules = collect_forbid_rules(analysis, &focus.tags);

    let mut files = focus.files;
    files.sort_by(|a, b| {
        let a_fac = focus.facade.as_deref() == Some(a.path.as_str());
        let b_fac = focus.facade.as_deref() == Some(b.path.as_str());
        b_fac.cmp(&a_fac).then_with(|| a.path.cmp(&b.path))
    });

    let own_contracts: Vec<String> = bundle
        .block
        .files
        .iter()
        .flat_map(|f| {
            f.contracts
                .iter()
                .map(move |c| format!("{}:{} {}", f.path, c.line, c.signature))
        })
        .collect();

    let dep_set: BTreeSet<&str> = focus.dependencies.iter().map(String::as_str).collect();
    let mut neighbor_contracts = Vec::new();
    for nbr in &bundle.neighbors {
        let Some(nid) = nbr.block_id.as_deref() else {
            continue;
        };
        let relation = if dep_set.contains(nid) {
            "dependency"
        } else {
            "caller"
        };
        let contracts: Vec<String> = nbr
            .files
            .iter()
            .flat_map(|f| {
                f.contracts
                    .iter()
                    .map(move |c| format!("{}:{} {}", f.path, c.line, c.signature))
            })
            .take(MAX_NEIGHBOR_CONTRACTS)
            .collect();
        neighbor_contracts.push(BriefNeighborContracts {
            block_id: nid.to_string(),
            relation: relation.to_string(),
            contracts,
        });
    }
    neighbor_contracts.sort_by(|a, b| {
        let a_dep = a.relation == "dependency";
        let b_dep = b.relation == "dependency";
        b_dep.cmp(&a_dep).then_with(|| a.block_id.cmp(&b.block_id))
    });

    let matrix_items = collect_matrix_items(analysis, &focus.block_id);

    let mut seen_impact = BTreeSet::new();
    let mut impact_blocks = Vec::new();
    for id in impact
        .direct
        .into_iter()
        .chain(impact.indirect.into_iter().map(|e| e.id))
    {
        if seen_impact.insert(id.clone()) {
            impact_blocks.push(id);
        }
    }

    let canonical_blocks = super::analyzer_guard_rules::collect_brief_canonical_blocks(
        analysis,
        &focus.block_id,
        &focus.dependencies,
    );

    Ok(BriefReport {
        target: focus.target,
        block_id: focus.block_id,
        zone_id: focus.zone_id,
        layer: focus.layer,
        status: focus.status,
        tags: focus.tags,
        facade: focus.facade,
        summary: focus.summary,
        allowed_zone_deps,
        forbid_rules,
        files,
        own_contracts,
        neighbor_contracts,
        docs: focus.docs,
        learnings: Vec::new(),
        findings: focus.findings,
        cycle_cuts,
        matrix_items,
        tests,
        impact_blocks,
        canonical_blocks,
    })
}

fn collect_forbid_rules(analysis: &ArchitectureAnalysis, tags: &[String]) -> Vec<String> {
    let tag_set: BTreeSet<&str> = tags.iter().map(String::as_str).collect();
    let mut rules = Vec::new();
    for rule in &analysis.spec.rules.forbid_tag_deps {
        if !tag_set.contains(rule.from_tag.as_str()) {
            continue;
        }
        let mut entry = format!("{} -/-> [{}]", rule.from_tag, rule.to_tags.join(","));
        if !rule.reason.is_empty() {
            entry.push_str(&format!(" ({})", rule.reason));
        }
        rules.push(entry);
    }
    rules
}

fn collect_matrix_items(analysis: &ArchitectureAnalysis, block_id: &str) -> Vec<BriefMatrixItem> {
    let Ok(report) = compute_matrix_report(analysis, Some(block_id), false) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for m in report.matrices {
        for c in m.cells {
            items.push(BriefMatrixItem {
                matrix_id: m.id.clone(),
                row: c.row,
                col: c.col,
                expect: c.expect.unwrap_or_default(),
                test: c.test,
                is_gap: c.status != MatrixCellStatus::Green,
            });
        }
    }
    items
}

pub fn attach_brief_learnings(
    report: &mut BriefReport,
    learnings: &BTreeMap<String, Vec<String>>,
) {
    if let Some(items) = learnings.get(&report.block_id) {
        report.learnings = items.clone();
    }
}
