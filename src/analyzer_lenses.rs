use super::analyzer_layout::{collect_block_findings, group_files_by_block, health_from_findings};
use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::PerfReport;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FlowStepReport {
    pub index: usize,
    pub block: String,
    pub action: String,
    pub budget_ms: u64,
    pub share_pct: u64,
    pub health: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FlowItem {
    pub id: String,
    pub name: String,
    pub trigger: String,
    pub budget_ms: u64,
    pub steps_sum_ms: u64,
    pub over_budget: bool,
    pub health: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_total_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub actual_over_budget: bool,
    pub steps: Vec<FlowStepReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FlowReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    pub flows: Vec<FlowItem>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum MatrixCellStatus {
    Green,
    Yellow,
    Red,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixCellReport {
    pub cell: String,
    pub row_index: usize,
    pub col_index: usize,
    pub row: String,
    pub col: String,
    pub status: MatrixCellStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixEntry {
    pub id: String,
    pub name: String,
    pub rows: Vec<String>,
    pub cols: Vec<String>,
    pub green_count: usize,
    pub yellow_count: usize,
    pub red_count: usize,
    pub cells: Vec<MatrixCellReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    pub only_gaps: bool,
    pub total_green: usize,
    pub total_yellow: usize,
    pub total_red: usize,
    pub matrices: Vec<MatrixEntry>,
}

pub(super) fn build_block_health_map(analysis: &ArchitectureAnalysis) -> BTreeMap<String, String> {
    let files_by_block = group_files_by_block(&analysis.files);
    let mut map = BTreeMap::new();
    for b in &analysis.spec.blocks {
        let b_files = files_by_block
            .get(b.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let file_paths: BTreeSet<&str> = b_files.iter().map(|f| f.path.as_str()).collect();
        let findings = collect_block_findings(&analysis.report.findings, &b.id, &file_paths);
        map.insert(b.id.clone(), health_from_findings(&findings));
    }
    map
}

fn combine_health(cur: &str, next: &str) -> String {
    if cur == "red" || next == "red" {
        "red".to_string()
    } else if cur == "yellow" || next == "yellow" {
        "yellow".to_string()
    } else {
        "green".to_string()
    }
}

pub fn compute_flow_report(
    analysis: &ArchitectureAnalysis,
    flow_id: Option<&str>,
) -> Result<FlowReport, AnalyzerError> {
    let trimmed = flow_id.map(str::trim).filter(|s| !s.is_empty());
    let health_map = build_block_health_map(analysis);

    if let Some(target_id) = trimmed {
        if !analysis.spec.flows.iter().any(|f| f.id == target_id) {
            let known: Vec<&str> = analysis.spec.flows.iter().map(|f| f.id.as_str()).collect();
            return Err(AnalyzerError::new(format!(
                "Okänt flöde '{target_id}'. Kända flöden: {}",
                if known.is_empty() { "-".to_string() } else { known.join(", ") }
            )));
        }
    }

    let mut flows = Vec::new();
    for fl in &analysis.spec.flows {
        if let Some(target_id) = trimmed {
            if fl.id != target_id {
                continue;
            }
        }
        let mut steps_sum_ms = 0u64;
        let mut flow_health = "green".to_string();
        let mut steps = Vec::with_capacity(fl.steps.len());

        for (idx, step) in fl.steps.iter().enumerate() {
            steps_sum_ms = steps_sum_ms.saturating_add(step.budget_ms);
            let step_health = health_map
                .get(&step.block)
                .cloned()
                .unwrap_or_else(|| "yellow".to_string());
            flow_health = combine_health(&flow_health, &step_health);
            let share_pct = step
                .budget_ms
                .saturating_mul(100)
                .checked_div(fl.budget_ms)
                .unwrap_or(0);
            steps.push(FlowStepReport {
                index: idx + 1,
                block: step.block.clone(),
                action: step.action.clone(),
                budget_ms: step.budget_ms,
                share_pct,
                health: step_health,
                actual_ms: None,
            });
        }
        let over_budget = steps_sum_ms > fl.budget_ms;
        if over_budget {
            flow_health = combine_health(&flow_health, "yellow");
        }
        flows.push(FlowItem {
            id: fl.id.clone(),
            name: fl.name.clone(),
            trigger: fl.trigger.clone(),
            budget_ms: fl.budget_ms,
            steps_sum_ms,
            over_budget,
            health: flow_health,
            actual_total_ms: None,
            actual_over_budget: false,
            steps,
        });
    }

    Ok(FlowReport {
        filter: trimmed.map(str::to_string),
        flows,
    })
}

pub fn attach_flow_perf(report: &mut FlowReport, perf: &PerfReport) {
    for flow in &mut report.flows {
        let Some(meas) = perf.flows.get(&flow.id) else {
            continue;
        };
        let mut any_step = false;
        let mut step_sum = 0.0f64;
        for (idx, step) in flow.steps.iter_mut().enumerate() {
            let val = meas
                .steps_ms
                .get(idx)
                .copied()
                .or_else(|| meas.by_block_ms.get(&step.block).copied());
            step.actual_ms = val;
            if let Some(ms) = val {
                any_step = true;
                step_sum += ms;
            }
        }
        let total = meas.total_ms.or_else(|| any_step.then_some(step_sum));
        flow.actual_total_ms = total;
        flow.actual_over_budget = total.is_some_and(|ms| ms > flow.budget_ms as f64);
    }
}

pub fn compute_matrix_report(
    analysis: &ArchitectureAnalysis,
    filter: Option<&str>,
    only_gaps: bool,
) -> Result<MatrixReport, AnalyzerError> {
    let trimmed = filter.map(str::trim).filter(|s| !s.is_empty());
    let mut matrix_filter: Option<&str> = None;
    let mut block_filter: Option<&str> = None;

    if let Some(f) = trimmed {
        if analysis.spec.matrices.iter().any(|m| m.id == f) {
            matrix_filter = Some(f);
        } else if analysis.spec.blocks.iter().any(|b| b.id == f) {
            block_filter = Some(f);
        } else {
            let m_ids: Vec<&str> = analysis.spec.matrices.iter().map(|m| m.id.as_str()).collect();
            let b_ids: Vec<&str> = analysis.spec.blocks.iter().map(|b| b.id.as_str()).collect();
            return Err(AnalyzerError::new(format!(
                "Okänd matris eller kloss '{f}'. Matriser: [{}], Klossar: [{}]",
                m_ids.join(", "),
                b_ids.join(", ")
            )));
        }
    }

    let mut total_green = 0usize;
    let mut total_yellow = 0usize;
    let mut total_red = 0usize;
    let mut entries = Vec::new();

    for m in &analysis.spec.matrices {
        if let Some(mf) = matrix_filter {
            if m.id != mf {
                continue;
            }
        }
        let mut green_count = 0usize;
        let mut yellow_count = 0usize;
        let mut red_count = 0usize;
        let mut cells = Vec::new();

        for (r_idx, r_name) in m.rows.iter().enumerate() {
            for (c_idx, c_name) in m.cols.iter().enumerate() {
                let key = format!("{r_idx}:{c_idx}");
                let cell_opt = m.cells.get(&key);
                if let Some(bf) = block_filter {
                    if cell_opt.map(|c| c.owner.as_str()) != Some(bf) {
                        continue;
                    }
                }

                let status = match cell_opt {
                    None => MatrixCellStatus::Red,
                    Some(c) if c.expect.trim().is_empty() => MatrixCellStatus::Red,
                    Some(c)
                        if c.test
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .is_none() =>
                    {
                        MatrixCellStatus::Yellow
                    }
                    Some(_) => MatrixCellStatus::Green,
                };

                match status {
                    MatrixCellStatus::Green => green_count += 1,
                    MatrixCellStatus::Yellow => yellow_count += 1,
                    MatrixCellStatus::Red => red_count += 1,
                }
                if only_gaps && status == MatrixCellStatus::Green {
                    continue;
                }

                cells.push(MatrixCellReport {
                    cell: key,
                    row_index: r_idx,
                    col_index: c_idx,
                    row: r_name.clone(),
                    col: c_name.clone(),
                    status,
                    expect: cell_opt.map(|c| c.expect.clone()),
                    owner: cell_opt.map(|c| c.owner.clone()),
                    test: cell_opt.and_then(|c| c.test.clone()),
                });
            }
        }

        if block_filter.is_some() && green_count + yellow_count + red_count == 0 {
            continue;
        }
        total_green += green_count;
        total_yellow += yellow_count;
        total_red += red_count;
        entries.push(MatrixEntry {
            id: m.id.clone(),
            name: m.name.clone(),
            rows: m.rows.clone(),
            cols: m.cols.clone(),
            green_count,
            yellow_count,
            red_count,
            cells,
        });
    }

    Ok(MatrixReport {
        filter: trimmed.map(str::to_string),
        only_gaps,
        total_green,
        total_yellow,
        total_red,
        matrices: entries,
    })
}
