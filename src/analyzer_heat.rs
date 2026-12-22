use super::{AnalyzerError, ArchitectureAnalysis, BlockMatcher, ExcludeMatcher};
use crate::schema::normalize_rel_path;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const DEFAULT_HEAT_DAYS: u32 = 30;
pub const DEFAULT_MIN_SHARED_COMMITS: usize = 2;
pub const MAX_HEAT_COMMITS: usize = 2000;

fn default_heat_commit_limit() -> usize {
    MAX_HEAT_COMMITS
}

const MAX_BLOCKS_PER_COCHANGE_COMMIT: usize = 8;
const MAX_FILES_PER_COCHANGE_COMMIT: usize = 50;
const MAX_HOT_FILES_PER_BLOCK: usize = 5;
const MAX_PAIR_FILES: usize = 4;
const MIN_CONFIDENCE_PCT: u8 = 50;
const MIN_JACCARD_PCT: u8 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitFileTouch {
    pub path: String,
    pub added: usize,
    pub deleted: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCommitTouch {
    pub hash: String,
    pub date: String,
    pub files: Vec<GitFileTouch>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotFileEntry {
    pub path: String,
    pub commits: usize,
    pub churn_lines: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockHeatEntry {
    pub block_id: String,
    pub zone_id: String,
    pub commits: usize,
    pub file_touches: usize,
    pub lines_added: usize,
    pub lines_deleted: usize,
    pub churn_lines: usize,
    pub heat_pct: u8,
    pub heat_level: u8,
    pub last_commit_date: Option<String>,
    pub hot_files: Vec<HotFileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenCouplingEntry {
    pub block_a: String,
    pub block_b: String,
    pub zone_a: String,
    pub zone_b: String,
    pub shared_commits: usize,
    pub commits_a: usize,
    pub commits_b: usize,
    pub confidence_pct: u8,
    pub jaccard_pct: u8,
    pub last_shared_date: Option<String>,
    pub files_a: Vec<String>,
    pub files_b: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeatReport {
    pub project: String,
    pub window_days: u32,
    pub min_shared_commits: usize,
    pub zone_filter: Option<String>,
    pub total_commits: usize,
    #[serde(default = "default_heat_commit_limit")]
    pub commit_limit: usize,
    #[serde(default)]
    pub commit_limit_reached: bool,
    pub analyzed_commits: usize,
    pub cochange_commits: usize,
    pub skipped_bulk_commits: usize,
    pub max_block_commits: usize,
    pub hot_block_count: usize,
    pub code_coupled_count: usize,
    pub blocks: Vec<BlockHeatEntry>,
    pub hidden_couplings: Vec<HiddenCouplingEntry>,
}

#[derive(Default)]
struct FileAccum {
    commits: usize,
    churn_lines: usize,
}

#[derive(Default)]
struct BlockAccum {
    commits: usize,
    cochange_commits: usize,
    file_touches: usize,
    lines_added: usize,
    lines_deleted: usize,
    last_date: Option<String>,
    files: BTreeMap<String, FileAccum>,
}

#[derive(Default)]
struct PairAccum {
    shared_commits: usize,
    last_date: Option<String>,
    files_a: BTreeMap<String, usize>,
    files_b: BTreeMap<String, usize>,
}

fn update_latest_date(slot: &mut Option<String>, candidate: &str) {
    if candidate.is_empty() {
        return;
    }
    let replace = match slot.as_deref() {
        None => true,
        Some(prev) => candidate > prev,
    };
    if replace {
        *slot = Some(candidate.to_string());
    }
}

pub(super) fn round_pct(num: usize, den: usize) -> u8 {
    if den == 0 {
        return 0;
    }
    let rounded = (num.saturating_mul(100).saturating_add(den / 2)) / den;
    rounded.min(100) as u8
}

fn heat_level_for(commits: usize, heat_pct: u8) -> u8 {
    if commits == 0 {
        0
    } else if heat_pct <= 33 {
        1
    } else if heat_pct <= 69 {
        2
    } else {
        3
    }
}

fn top_file_paths(counts: &BTreeMap<String, usize>) -> Vec<String> {
    let mut ranked: Vec<(&String, usize)> = counts.iter().map(|(p, &c)| (p, c)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    ranked
        .into_iter()
        .take(MAX_PAIR_FILES)
        .map(|(p, _)| p.clone())
        .collect()
}

pub fn compute_heat_report(
    analysis: &ArchitectureAnalysis,
    commits: &[GitCommitTouch],
    window_days: u32,
    min_shared_commits: usize,
    zone_filter: Option<&str>,
    commit_limit_reached: bool,
) -> Result<HeatReport, AnalyzerError> {
    let norm_zone = zone_filter.map(str::trim).filter(|s| !s.is_empty());
    if let Some(zf) = norm_zone {
        if !analysis.spec.zones.iter().any(|z| z.id == zf) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zf}'.")));
        }
    }

    let matcher = BlockMatcher::new(&analysis.spec)?;
    let exclude = ExcludeMatcher::new(&analysis.spec)?;
    let block_zone: BTreeMap<&str, &str> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b.zone.as_str()))
        .collect();
    let code_pairs: BTreeSet<(String, String)> = analysis
        .block_edges
        .iter()
        .map(|e| {
            if e.from <= e.to {
                (e.from.clone(), e.to.clone())
            } else {
                (e.to.clone(), e.from.clone())
            }
        })
        .collect();

    let min_shared = min_shared_commits.max(1);
    let mut block_accums: BTreeMap<String, BlockAccum> = BTreeMap::new();
    let mut pair_accums: BTreeMap<(String, String), PairAccum> = BTreeMap::new();
    let mut analyzed_commits = 0usize;
    let mut cochange_commits = 0usize;
    let mut skipped_bulk_commits = 0usize;

    // Deduplicera per commit-hash i deterministisk ordning så omvänd indata ger exakt samma resultat.
    let mut seen_hashes: BTreeSet<&str> = BTreeSet::new();
    let mut unique_commits: Vec<&GitCommitTouch> = commits
        .iter()
        .filter(|c| seen_hashes.insert(c.hash.as_str()))
        .collect();
    unique_commits.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.hash.cmp(&b.hash)));
    let limit_reached = commit_limit_reached || unique_commits.len() > MAX_HEAT_COMMITS;
    if unique_commits.len() > MAX_HEAT_COMMITS {
        let excess = unique_commits.len() - MAX_HEAT_COMMITS;
        unique_commits.drain(..excess);
    }

    for commit in &unique_commits {
        let mut touched_by_block: BTreeMap<String, BTreeMap<String, (usize, usize)>> =
            BTreeMap::new();
        let mut mapped_unique_files: BTreeSet<String> = BTreeSet::new();

        for file in &commit.files {
            let norm_path = normalize_rel_path(&file.path);
            if exclude.is_excluded(&norm_path) {
                continue;
            }
            let Some(block_id) = matcher.match_path(&norm_path) else {
                continue;
            };
            mapped_unique_files.insert(norm_path.clone());
            let entry = touched_by_block
                .entry(block_id)
                .or_default()
                .entry(norm_path)
                .or_insert((0, 0));
            entry.0 = entry.0.saturating_add(file.added);
            entry.1 = entry.1.saturating_add(file.deleted);
        }

        if touched_by_block.is_empty() {
            continue;
        }
        analyzed_commits += 1;

        for (block_id, files) in &touched_by_block {
            let b_acc = block_accums.entry(block_id.clone()).or_default();
            b_acc.commits += 1;
            b_acc.file_touches = b_acc.file_touches.saturating_add(files.len());
            update_latest_date(&mut b_acc.last_date, &commit.date);
            for (path, &(added, deleted)) in files {
                b_acc.lines_added = b_acc.lines_added.saturating_add(added);
                b_acc.lines_deleted = b_acc.lines_deleted.saturating_add(deleted);
                let f_acc = b_acc.files.entry(path.clone()).or_default();
                f_acc.commits += 1;
                f_acc.churn_lines = f_acc
                    .churn_lines
                    .saturating_add(added.saturating_add(deleted));
            }
        }

        let is_bulk = mapped_unique_files.len() > MAX_FILES_PER_COCHANGE_COMMIT
            || touched_by_block.len() > MAX_BLOCKS_PER_COCHANGE_COMMIT;
        if is_bulk {
            skipped_bulk_commits += 1;
            continue;
        }
        // Inkludera även ensam-commits (1 kloss) i nämnaren för confidence/Jaccard så oberoende klossar inte får falska 100 %.
        for bid in touched_by_block.keys() {
            if let Some(b_acc) = block_accums.get_mut(bid) {
                b_acc.cochange_commits += 1;
            }
        }
        if touched_by_block.len() < 2 {
            continue;
        }
        cochange_commits += 1;
        let block_ids: Vec<String> = touched_by_block.keys().cloned().collect();
        for i in 0..block_ids.len() {
            for j in (i + 1)..block_ids.len() {
                let a = &block_ids[i];
                let b = &block_ids[j];
                let p_acc = pair_accums.entry((a.clone(), b.clone())).or_default();
                p_acc.shared_commits += 1;
                update_latest_date(&mut p_acc.last_date, &commit.date);
                if let Some(files_a) = touched_by_block.get(a) {
                    for p in files_a.keys() {
                        *p_acc.files_a.entry(p.clone()).or_insert(0) += 1;
                    }
                }
                if let Some(files_b) = touched_by_block.get(b) {
                    for p in files_b.keys() {
                        *p_acc.files_b.entry(p.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    let max_block_commits = block_accums.values().map(|b| b.commits).max().unwrap_or(0);
    let mut blocks: Vec<BlockHeatEntry> = Vec::new();
    for (block_id, acc) in &block_accums {
        let zone_id = block_zone
            .get(block_id.as_str())
            .copied()
            .unwrap_or("")
            .to_string();
        if norm_zone.is_some_and(|zf| zone_id != zf) {
            continue;
        }
        let churn_lines = acc.lines_added.saturating_add(acc.lines_deleted);
        let heat_pct = round_pct(acc.commits, max_block_commits);
        let heat_level = heat_level_for(acc.commits, heat_pct);
        let mut hot_files: Vec<HotFileEntry> = acc
            .files
            .iter()
            .map(|(path, fa)| HotFileEntry {
                path: path.clone(),
                commits: fa.commits,
                churn_lines: fa.churn_lines,
            })
            .collect();
        hot_files.sort_by(|a, b| {
            b.commits
                .cmp(&a.commits)
                .then_with(|| b.churn_lines.cmp(&a.churn_lines))
                .then_with(|| a.path.cmp(&b.path))
        });
        hot_files.truncate(MAX_HOT_FILES_PER_BLOCK);

        blocks.push(BlockHeatEntry {
            block_id: block_id.clone(),
            zone_id,
            commits: acc.commits,
            file_touches: acc.file_touches,
            lines_added: acc.lines_added,
            lines_deleted: acc.lines_deleted,
            churn_lines,
            heat_pct,
            heat_level,
            last_commit_date: acc.last_date.clone(),
            hot_files,
        });
    }
    blocks.sort_by(|a, b| {
        b.commits
            .cmp(&a.commits)
            .then_with(|| b.churn_lines.cmp(&a.churn_lines))
            .then_with(|| a.block_id.cmp(&b.block_id))
    });

    let mut code_coupled_count = 0usize;
    let mut hidden_couplings: Vec<HiddenCouplingEntry> = Vec::new();
    for ((block_a, block_b), p_acc) in &pair_accums {
        if p_acc.shared_commits < min_shared {
            continue;
        }
        let zone_a = block_zone
            .get(block_a.as_str())
            .copied()
            .unwrap_or("")
            .to_string();
        let zone_b = block_zone
            .get(block_b.as_str())
            .copied()
            .unwrap_or("")
            .to_string();
        if let Some(zf) = norm_zone {
            if zone_a != zf && zone_b != zf {
                continue;
            }
        }
        if code_pairs.contains(&(block_a.clone(), block_b.clone())) {
            code_coupled_count += 1;
            continue;
        }
        let commits_a = block_accums
            .get(block_a)
            .map(|b| b.cochange_commits)
            .unwrap_or(0)
            .max(p_acc.shared_commits);
        let commits_b = block_accums
            .get(block_b)
            .map(|b| b.cochange_commits)
            .unwrap_or(0)
            .max(p_acc.shared_commits);
        let min_c = commits_a.min(commits_b).max(1);
        let union_c = commits_a
            .saturating_add(commits_b)
            .saturating_sub(p_acc.shared_commits)
            .max(1);
        let confidence_pct = round_pct(p_acc.shared_commits, min_c);
        let jaccard_pct = round_pct(p_acc.shared_commits, union_c);
        if confidence_pct < MIN_CONFIDENCE_PCT && jaccard_pct < MIN_JACCARD_PCT {
            continue;
        }
        hidden_couplings.push(HiddenCouplingEntry {
            block_a: block_a.clone(),
            block_b: block_b.clone(),
            zone_a,
            zone_b,
            shared_commits: p_acc.shared_commits,
            commits_a,
            commits_b,
            confidence_pct,
            jaccard_pct,
            last_shared_date: p_acc.last_date.clone(),
            files_a: top_file_paths(&p_acc.files_a),
            files_b: top_file_paths(&p_acc.files_b),
        });
    }
    hidden_couplings.sort_by(|a, b| {
        b.shared_commits
            .cmp(&a.shared_commits)
            .then_with(|| b.confidence_pct.cmp(&a.confidence_pct))
            .then_with(|| b.jaccard_pct.cmp(&a.jaccard_pct))
            .then_with(|| a.block_a.cmp(&b.block_a))
            .then_with(|| a.block_b.cmp(&b.block_b))
    });

    let hot_block_count = blocks.iter().filter(|b| b.heat_level >= 2).count();
    Ok(HeatReport {
        project: analysis.spec.meta.project.clone(),
        window_days,
        min_shared_commits: min_shared,
        zone_filter: norm_zone.map(str::to_string),
        total_commits: unique_commits.len(),
        commit_limit: MAX_HEAT_COMMITS,
        commit_limit_reached: limit_reached,
        analyzed_commits,
        cochange_commits,
        skipped_bulk_commits,
        max_block_commits,
        hot_block_count,
        code_coupled_count,
        blocks,
        hidden_couplings,
    })
}
