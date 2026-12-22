use super::analyzer_heat::{round_pct, BlockHeatEntry, HeatReport};
use super::analyzer_tests_map::compute_block_tests;
use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{BlockStatus, ObservedFile, ObservedTestFile, Severity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const DEFAULT_HOTSPOTS_LIMIT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotspotScoringMode {
    Combined,
    Structural,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotspotBlockEntry {
    pub block_id: String,
    pub zone_id: String,
    pub risk_score: u8,
    pub risk_level: RiskLevel,
    pub heat_score: u8,
    pub impact_score: u8,
    pub size_score: u8,
    pub test_gap_score: u8,
    pub finding_bonus: u8,
    pub commits: usize,
    pub churn_lines: usize,
    pub blast_blocks: usize,
    pub file_count: usize,
    pub total_lines: usize,
    pub near_limit_files: usize,
    pub test_file_count: usize,
    pub red_findings: usize,
    pub yellow_findings: usize,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotspotsReport {
    pub project: String,
    pub window_days: u32,
    pub zone_filter: Option<String>,
    pub limit: usize,
    pub total_scored_blocks: usize,
    pub git_available: bool,
    pub analyzed_commits: usize,
    pub scoring_mode: HotspotScoringMode,
    pub high_risk_count: usize,
    pub medium_risk_count: usize,
    pub blocks: Vec<HotspotBlockEntry>,
}

struct CandidateBlock<'a> {
    block_id: &'a str,
    zone_id: &'a str,
    file_count: usize,
    total_lines: usize,
    near_limit_files: usize,
    blast_blocks: usize,
}

fn count_blast_blocks(rev_adj: &BTreeMap<&str, Vec<&str>>, start: &str) -> usize {
    let mut visited: BTreeSet<&str> = BTreeSet::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    visited.insert(start);
    queue.push_back(start);

    while let Some(cur) = queue.pop_front() {
        if let Some(dependents) = rev_adj.get(cur) {
            for &dep in dependents {
                if visited.insert(dep) {
                    queue.push_back(dep);
                }
            }
        }
    }
    visited.len().saturating_sub(1)
}

fn test_gap_score_for(test_file_count: usize) -> u8 {
    match test_file_count {
        0 => 100,
        1 => 40,
        2 => 15,
        _ => 0,
    }
}

fn risk_level_for(score: u8) -> RiskLevel {
    if score >= 65 {
        RiskLevel::High
    } else if score >= 35 {
        RiskLevel::Medium
    } else {
        RiskLevel::Low
    }
}

pub fn compute_hotspots_report(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    heat_report: Option<&HeatReport>,
    window_days: u32,
    zone_filter: Option<&str>,
    limit: usize,
) -> Result<HotspotsReport, AnalyzerError> {
    let norm_zone = zone_filter.map(str::trim).filter(|s| !s.is_empty());
    if let Some(zf) = norm_zone {
        if !analysis.spec.zones.iter().any(|z| z.id == zf) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zf}'.")));
        }
    }

    let git_available = heat_report.is_some();
    let analyzed_commits = heat_report.map(|h| h.analyzed_commits).unwrap_or(0);

    let heat_by_block: BTreeMap<&str, &BlockHeatEntry> = heat_report
        .map(|h| h.blocks.iter().map(|b| (b.block_id.as_str(), b)).collect())
        .unwrap_or_default();

    let mut files_by_block: BTreeMap<&str, Vec<&ObservedFile>> = BTreeMap::new();
    for file in &analysis.files {
        if let Some(bid) = file.block_id.as_deref() {
            files_by_block.entry(bid).or_default().push(file);
        }
    }

    let mut rev_adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for edge in &analysis.block_edges {
        if edge.from != edge.to {
            rev_adj
                .entry(edge.to.as_str())
                .or_default()
                .push(edge.from.as_str());
        }
    }

    let mut findings_by_block: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for finding in &analysis.report.findings {
        let Some(bid) = finding.block_id.as_deref() else {
            continue;
        };
        let counts = findings_by_block.entry(bid).or_insert((0, 0));
        match finding.severity {
            Severity::Red => counts.0 = counts.0.saturating_add(1),
            Severity::Yellow => counts.1 = counts.1.saturating_add(1),
            Severity::Info => {}
        }
    }

    let block_tests = compute_block_tests(analysis, test_files);
    let max_file_lines = analysis.spec.rules.max_file_lines;

    let mut candidates: Vec<CandidateBlock<'_>> = Vec::new();
    for block in &analysis.spec.blocks {
        if block.status == BlockStatus::Planned {
            continue;
        }
        let Some(files) = files_by_block.get(block.id.as_str()) else {
            continue;
        };
        if files.is_empty() {
            continue;
        }
        let total_lines = files
            .iter()
            .fold(0usize, |acc, f| acc.saturating_add(f.lines));
        let near_limit_files = files
            .iter()
            .filter(|f| f.lines.saturating_mul(10) >= max_file_lines.saturating_mul(9))
            .count();
        let blast_blocks = count_blast_blocks(&rev_adj, block.id.as_str());
        candidates.push(CandidateBlock {
            block_id: block.id.as_str(),
            zone_id: block.zone.as_str(),
            file_count: files.len(),
            total_lines,
            near_limit_files,
            blast_blocks,
        });
    }

    // Normalisera alltid över samtliga aktiva klossar (exkl. Planned/0-fils) så zonfilter inte snedvrider poäng eller ordning.
    let max_blast_blocks = candidates
        .iter()
        .map(|c| c.blast_blocks)
        .max()
        .unwrap_or(0);
    let max_total_lines = candidates
        .iter()
        .map(|c| c.total_lines)
        .max()
        .unwrap_or(0);
    let max_commits = candidates
        .iter()
        .map(|c| heat_by_block.get(c.block_id).map(|h| h.commits).unwrap_or(0))
        .max()
        .unwrap_or(0);
    let effective_mode = if git_available && analyzed_commits > 0 && max_commits > 0 {
        HotspotScoringMode::Combined
    } else {
        HotspotScoringMode::Structural
    };

    let mut blocks: Vec<HotspotBlockEntry> = Vec::with_capacity(candidates.len());
    for cand in candidates {
        if norm_zone.is_some_and(|zf| cand.zone_id != zf) {
            continue;
        }
        let (commits, churn_lines) = heat_by_block
            .get(cand.block_id)
            .map(|h| (h.commits, h.churn_lines))
            .unwrap_or((0, 0));
        let heat_score = round_pct(commits, max_commits);
        let impact_score = round_pct(cand.blast_blocks, max_blast_blocks);
        let size_score = round_pct(cand.total_lines, max_total_lines)
            .saturating_add(if cand.near_limit_files > 0 { 15 } else { 0 })
            .min(100);
        let test_file_count = block_tests
            .get(cand.block_id)
            .map(Vec::len)
            .unwrap_or(0);
        let test_gap_score = test_gap_score_for(test_file_count);
        let (red_findings, yellow_findings) = findings_by_block
            .get(cand.block_id)
            .copied()
            .unwrap_or((0, 0));
        let finding_bonus: u8 = if red_findings > 0 {
            10
        } else if yellow_findings > 0 {
            5
        } else {
            0
        };

        let base_score: u32 = match effective_mode {
            HotspotScoringMode::Combined => {
                (u32::from(heat_score) * 35
                    + u32::from(impact_score) * 25
                    + u32::from(size_score) * 20
                    + u32::from(test_gap_score) * 20
                    + 50)
                    / 100
            }
            HotspotScoringMode::Structural => {
                (u32::from(impact_score) * 40
                    + u32::from(size_score) * 30
                    + u32::from(test_gap_score) * 30
                    + 50)
                    / 100
            }
        };
        let risk_score = (base_score + u32::from(finding_bonus)).min(100) as u8;
        let risk_level = risk_level_for(risk_score);

        let mut reasons = Vec::new();
        if heat_score >= 60 {
            reasons.push("high_heat".to_string());
        }
        if impact_score >= 60 && cand.blast_blocks >= 2 {
            reasons.push("wide_blast_radius".to_string());
        }
        if size_score >= 65 {
            reasons.push("large_block".to_string());
        }
        if cand.near_limit_files > 0 {
            reasons.push("near_line_limit".to_string());
        }
        if test_file_count == 0 {
            reasons.push("no_tests".to_string());
        }
        if test_file_count == 1 && (cand.blast_blocks >= 2 || commits >= 3) {
            reasons.push("weak_test_coverage".to_string());
        }
        if red_findings + yellow_findings > 0 {
            reasons.push("has_findings".to_string());
        }

        blocks.push(HotspotBlockEntry {
            block_id: cand.block_id.to_string(),
            zone_id: cand.zone_id.to_string(),
            risk_score,
            risk_level,
            heat_score,
            impact_score,
            size_score,
            test_gap_score,
            finding_bonus,
            commits,
            churn_lines,
            blast_blocks: cand.blast_blocks,
            file_count: cand.file_count,
            total_lines: cand.total_lines,
            near_limit_files: cand.near_limit_files,
            test_file_count,
            red_findings,
            yellow_findings,
            reasons,
        });
    }

    blocks.sort_by(|a, b| {
        b.risk_score
            .cmp(&a.risk_score)
            .then_with(|| b.commits.cmp(&a.commits))
            .then_with(|| b.blast_blocks.cmp(&a.blast_blocks))
            .then_with(|| b.total_lines.cmp(&a.total_lines))
            .then_with(|| a.block_id.cmp(&b.block_id))
    });

    let total_scored_blocks = blocks.len();
    let high_risk_count = blocks
        .iter()
        .filter(|b| b.risk_level == RiskLevel::High)
        .count();
    let medium_risk_count = blocks
        .iter()
        .filter(|b| b.risk_level == RiskLevel::Medium)
        .count();
    let effective_limit = limit.max(1);
    blocks.truncate(effective_limit);

    Ok(HotspotsReport {
        project: analysis.spec.meta.project.clone(),
        window_days,
        zone_filter: norm_zone.map(str::to_string),
        limit: effective_limit,
        total_scored_blocks,
        git_available,
        analyzed_commits,
        scoring_mode: effective_mode,
        high_risk_count,
        medium_risk_count,
        blocks,
    })
}
