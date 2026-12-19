use super::analyzer_types::ArchitectureAnalysis;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrendPoint {
    pub commit: String,
    pub short_commit: String,
    pub date: String,
    pub subject: String,
    pub file_count: usize,
    pub block_count: usize,
    pub red_count: usize,
    pub yellow_count: usize,
    pub cycle_count: usize,
    pub over_limit_files: usize,
    pub block_edge_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrendReport {
    pub project: String,
    pub points: Vec<TrendPoint>,
    pub delta_red: i64,
    pub delta_yellow: i64,
    pub delta_cycles: i64,
    pub delta_files: i64,
    pub delta_edges: i64,
}

pub fn trend_point_from_analysis(
    commit: &str,
    date: &str,
    subject: &str,
    analysis: &ArchitectureAnalysis,
) -> TrendPoint {
    let commit_clean = commit.trim().to_string();
    let short_commit: String = commit_clean.chars().take(7).collect();
    let max_lines = analysis.spec.rules.max_file_lines;
    let over_limit_files = analysis.files.iter().filter(|f| f.lines > max_lines).count();

    TrendPoint {
        commit: commit_clean,
        short_commit,
        date: date.trim().to_string(),
        subject: subject.trim().to_string(),
        file_count: analysis.report.file_count,
        block_count: analysis.report.block_count,
        red_count: analysis.report.red_count,
        yellow_count: analysis.report.yellow_count,
        cycle_count: analysis.cycles.len(),
        over_limit_files,
        block_edge_count: analysis.block_edges.len(),
    }
}

pub fn build_trend_report(project: &str, points: Vec<TrendPoint>) -> TrendReport {
    let mut ordered = points;
    // Stabil sortering på datum: behåller commit-ordning inom samma dag (äldst -> nyast)
    // och ordnar äldst -> nyast om indata kom i omvänd datumordning.
    ordered.sort_by(|a, b| a.date.cmp(&b.date));

    let (delta_red, delta_yellow, delta_cycles, delta_files, delta_edges) =
        if ordered.len() >= 2 {
            let first = &ordered[0];
            let last = &ordered[ordered.len() - 1];
            (
                last.red_count as i64 - first.red_count as i64,
                last.yellow_count as i64 - first.yellow_count as i64,
                last.cycle_count as i64 - first.cycle_count as i64,
                last.file_count as i64 - first.file_count as i64,
                last.block_edge_count as i64 - first.block_edge_count as i64,
            )
        } else {
            (0, 0, 0, 0, 0)
        };

    TrendReport {
        project: project.to_string(),
        points: ordered,
        delta_red,
        delta_yellow,
        delta_cycles,
        delta_files,
        delta_edges,
    }
}
