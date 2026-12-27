use super::analyzer_brief::{compute_brief_report, BriefNeighborContracts};
use super::analyzer_types::{ArchitectureAnalysis, BlockTestLink, FocusDoc};
use crate::schema::{BlockSpec, ObservedDoc, ObservedFile, ObservedTestFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MIN_CONFIDENT_SCORE: usize = 8;
const MAX_REASONS_PER_BLOCK: usize = 6;
const MAX_KEY_FILES_PER_BLOCK: usize = 6;

const STOPWORDS: &[&str] = &[
    "add", "all", "an", "and", "are", "as", "at", "att", "av", "be", "bort", "but", "by", "bygga",
    "can", "change", "create", "de", "delete", "den", "det", "din", "ditt", "där", "eller", "en",
    "ett", "fix", "fixa", "for", "from", "från", "får", "för", "get", "göra", "har", "how", "hur",
    "här", "in", "inte", "into", "is", "it", "jag", "kan", "lägga", "make", "med", "men", "min",
    "mitt", "new", "not", "ny", "nya", "nytt", "när", "och", "of", "om", "on", "onto", "or", "på",
    "remove", "set", "ska", "skapa", "som", "ta", "that", "the", "this", "till", "to", "update",
    "use", "vad", "var", "vi", "vid", "was", "were", "what", "when", "where", "will", "with",
    "ändra", "är",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskBlockHit {
    pub block_id: String,
    pub zone_id: String,
    pub layer: u32,
    pub score: usize,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neighbor_contracts: Vec<BriefNeighborContracts>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<FocusDoc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub learnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<BlockTestLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskContextReport {
    pub query: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tokens: Vec<String>,
    pub confident: bool,
    pub ambiguous: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<TaskBlockHit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neighbor_contracts: Vec<BriefNeighborContracts>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<FocusDoc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub learnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<BlockTestLink>,
}

struct ScoredBlock<'a> {
    block: &'a BlockSpec,
    layer: u32,
    score: usize,
    reasons: Vec<String>,
    matched_files: Vec<String>,
}

pub fn compute_task_context(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    learnings: &BTreeMap<String, Vec<String>>,
    query: &str,
    max_blocks: usize,
) -> TaskContextReport {
    let trimmed = query.trim();
    let tokens = tokenize_query(trimmed);
    if tokens.is_empty() {
        return empty_report(trimmed, tokens);
    }

    let zone_layers: BTreeMap<&str, u32> = analysis
        .spec
        .zones
        .iter()
        .map(|z| (z.id.as_str(), z.layer))
        .collect();
    let mut files_by_block: BTreeMap<&str, Vec<&ObservedFile>> = BTreeMap::new();
    for f in &analysis.files {
        if let Some(bid) = f.block_id.as_deref() {
            files_by_block.entry(bid).or_default().push(f);
        }
    }
    let obs_docs_by_path: BTreeMap<&str, &ObservedDoc> = analysis
        .docs
        .iter()
        .map(|d| (d.path.as_str(), d))
        .collect();

    let mut scored: Vec<ScoredBlock<'_>> = Vec::new();
    for block in &analysis.spec.blocks {
        let b_files = files_by_block
            .get(block.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let b_learnings = learnings
            .get(&block.id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let (score, reasons, matched_files) =
            score_block(analysis, block, b_files, &obs_docs_by_path, b_learnings, &tokens);
        if score > 0 {
            let layer = zone_layers.get(block.zone.as_str()).copied().unwrap_or(0);
            scored.push(ScoredBlock {
                block,
                layer,
                score,
                reasons,
                matched_files,
            });
        }
    }

    scored.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.block.id.cmp(&b.block.id))
    });

    if scored.is_empty() {
        return empty_report(trimmed, tokens);
    }

    let top = scored[0].score;
    let second = scored.get(1).map(|s| s.score).unwrap_or(0);
    let ambiguous =
        top < MIN_CONFIDENT_SCORE || (second > 0 && top.saturating_mul(10) < second.saturating_mul(13));
    let confident = top >= MIN_CONFIDENT_SCORE && !ambiguous;

    let limit = max_blocks.max(1);
    let mut blocks = Vec::new();
    let mut seen_key_files = BTreeSet::new();
    let mut all_key_files = Vec::new();
    let mut all_neighbors: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut all_docs: BTreeMap<String, FocusDoc> = BTreeMap::new();
    let mut all_learnings = BTreeSet::new();
    let mut all_tests: BTreeMap<String, BlockTestLink> = BTreeMap::new();

    for entry in scored.into_iter().take(limit) {
        let brief = compute_brief_report(analysis, test_files, &entry.block.id).ok();
        let b_learnings = learnings
            .get(&entry.block.id)
            .cloned()
            .unwrap_or_default();
        let key_files = build_key_files(
            entry.block.facade.as_deref(),
            &entry.matched_files,
            brief.as_ref().map(|b| b.files.as_slice()).unwrap_or(&[]),
        );
        for f in &key_files {
            if seen_key_files.insert(f.clone()) {
                all_key_files.push(f.clone());
            }
        }
        let neighbor_contracts = brief
            .as_ref()
            .map(|b| b.neighbor_contracts.clone())
            .unwrap_or_default();
        for n in &neighbor_contracts {
            let set = all_neighbors
                .entry((n.block_id.clone(), n.relation.clone()))
                .or_default();
            set.extend(n.contracts.iter().cloned());
        }
        let docs = brief
            .as_ref()
            .map(|b| b.docs.clone())
            .unwrap_or_default();
        for d in &docs {
            all_docs.entry(d.id.clone()).or_insert_with(|| d.clone());
        }
        for l in &b_learnings {
            all_learnings.insert(l.clone());
        }
        let tests = brief
            .as_ref()
            .map(|b| b.tests.clone())
            .unwrap_or_default();
        for t in &tests {
            all_tests
                .entry(t.path.clone())
                .or_insert_with(|| t.clone());
        }

        blocks.push(TaskBlockHit {
            block_id: entry.block.id.clone(),
            zone_id: entry.block.zone.clone(),
            layer: entry.layer,
            score: entry.score,
            summary: entry.block.summary.clone(),
            facade: entry.block.facade.clone(),
            reasons: entry.reasons,
            key_files,
            neighbor_contracts,
            docs,
            learnings: b_learnings,
            tests,
        });
    }

    let neighbor_contracts = all_neighbors
        .into_iter()
        .map(|((block_id, relation), contracts)| BriefNeighborContracts {
            block_id,
            relation,
            contracts: contracts.into_iter().collect(),
        })
        .collect();

    TaskContextReport {
        query: trimmed.to_string(),
        tokens,
        confident,
        ambiguous,
        blocks,
        key_files: all_key_files,
        neighbor_contracts,
        docs: all_docs.into_values().collect(),
        learnings: all_learnings.into_iter().collect(),
        tests: all_tests.into_values().collect(),
    }
}

fn empty_report(query: &str, tokens: Vec<String>) -> TaskContextReport {
    TaskContextReport {
        query: query.to_string(),
        tokens,
        confident: false,
        ambiguous: false,
        blocks: Vec::new(),
        key_files: Vec::new(),
        neighbor_contracts: Vec::new(),
        docs: Vec::new(),
        learnings: Vec::new(),
        tests: Vec::new(),
    }
}

fn tokenize_query(query: &str) -> Vec<String> {
    let raw: Vec<String> = split_words(query);
    let filtered: BTreeSet<String> = raw
        .iter()
        .filter(|w| w.chars().count() >= 2 && STOPWORDS.binary_search(&w.as_str()).is_err())
        .cloned()
        .collect();
    if !filtered.is_empty() {
        return filtered.into_iter().collect();
    }
    let fallback: BTreeSet<String> = raw
        .into_iter()
        .filter(|w| w.chars().count() >= 2)
        .collect();
    fallback.into_iter().collect()
}

fn split_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn match_strength(text: &str, token: &str) -> u8 {
    let lower = text.to_lowercase();
    if lower == token {
        return 2;
    }
    let words = split_words(&lower);
    if words.iter().any(|w| w == token) {
        return 2;
    }
    let t_len = token.chars().count();
    if t_len >= 4
        && words.iter().any(|w| {
            let w_len = w.chars().count();
            w.starts_with(token) || (w_len >= 4 && token.starts_with(w.as_str()))
        })
    {
        return 1;
    }
    if t_len >= 5 && lower.contains(token) {
        return 1;
    }
    0
}

fn weight_for(strength: u8, exact: usize, partial: usize) -> usize {
    match strength {
        2 => exact,
        1 => partial,
        _ => 0,
    }
}

fn score_block(
    analysis: &ArchitectureAnalysis,
    block: &BlockSpec,
    files: &[&ObservedFile],
    obs_docs: &BTreeMap<&str, &ObservedDoc>,
    learnings: &[String],
    tokens: &[String],
) -> (usize, Vec<String>, Vec<String>) {
    let mut score = 0usize;
    let mut matched_tokens = BTreeSet::new();
    let mut reasons = BTreeSet::new();
    let mut matched_files = BTreeSet::new();

    for t in tokens {
        let mut hit_token = false;

        let id_w = weight_for(match_strength(&block.id, t), 10, 6);
        if id_w > 0 {
            score += id_w;
            hit_token = true;
            reasons.insert(format!("block:{}", block.id));
        }

        for tag in &block.tags {
            let w = weight_for(match_strength(tag, t), 7, 4);
            if w > 0 {
                score += w;
                hit_token = true;
                reasons.insert(format!("tag:{tag}"));
                break;
            }
        }

        let mut sym_best = 0usize;
        let mut sym_hit: Option<&str> = None;
        for sym in &block.symbols {
            let w = weight_for(match_strength(sym, t), 8, 5);
            if w > sym_best {
                sym_best = w;
                sym_hit = Some(sym.as_str());
            }
        }
        if sym_best > 0 {
            score += sym_best;
            hit_token = true;
            if let Some(s) = sym_hit {
                reasons.insert(format!("symbol:{s}"));
            }
        }

        let mut file_best = 0usize;
        let mut contract_best = 0usize;
        let mut contract_hit: Option<&str> = None;
        for f in files {
            let fname = f.path.rsplit('/').next().unwrap_or(&f.path);
            let fw = weight_for(match_strength(fname, t), 7, 4)
                .max(weight_for(match_strength(&f.path, t), 6, 3));
            if fw > 0 {
                matched_files.insert(f.path.clone());
                if fw > file_best {
                    file_best = fw;
                    reasons.insert(format!("file:{fname}"));
                }
            }
            for c in &f.contracts {
                let cw = weight_for(match_strength(&c.name, t), 8, 5);
                if cw > contract_best {
                    contract_best = cw;
                    contract_hit = Some(c.name.as_str());
                    matched_files.insert(f.path.clone());
                } else if t.chars().count() >= 4
                    && (c.doc.as_deref().is_some_and(|d| match_strength(d, t) > 0)
                        || match_strength(&c.signature, t) == 2)
                    && 2 > contract_best
                {
                    contract_best = 2;
                    contract_hit = Some(c.name.as_str());
                    matched_files.insert(f.path.clone());
                }
            }
        }
        if file_best > 0 {
            score += file_best;
            hit_token = true;
        }
        if contract_best > 0 {
            score += contract_best;
            hit_token = true;
            if let Some(name) = contract_hit {
                reasons.insert(format!("contract:{name}"));
            }
        }

        let sum_w = weight_for(match_strength(&block.summary, t), 5, 3);
        if sum_w > 0 {
            score += sum_w;
            hit_token = true;
            reasons.insert(format!("summary:{t}"));
        }

        for doc in analysis
            .spec
            .docs
            .iter()
            .filter(|d| d.blocks.iter().any(|b| b == &block.id))
        {
            let mut dw = weight_for(match_strength(&doc.title, t), 4, 2)
                .max(weight_for(match_strength(&doc.summary, t), 4, 2));
            for tag in &doc.tags {
                dw = dw.max(weight_for(match_strength(tag, t), 4, 2));
            }
            if let Some(obs) = obs_docs.get(doc.path.as_str()) {
                for h in &obs.headings {
                    dw = dw.max(weight_for(match_strength(h, t), 4, 2));
                }
            }
            if dw > 0 {
                score += dw;
                hit_token = true;
                reasons.insert(format!("doc:{}", doc.id));
                break;
            }
        }

        for item in learnings {
            let lw = weight_for(match_strength(item, t), 3, 2);
            if lw > 0 {
                score += lw;
                hit_token = true;
                reasons.insert(format!("learning:{t}"));
                break;
            }
        }

        if hit_token {
            matched_tokens.insert(t.clone());
        }
    }

    if matched_tokens.len() > 1 {
        score += (matched_tokens.len() - 1).saturating_mul(4);
    }

    (
        score,
        reasons.into_iter().take(MAX_REASONS_PER_BLOCK).collect(),
        matched_files.into_iter().collect(),
    )
}

fn build_key_files(
    facade: Option<&str>,
    matched_files: &[String],
    all_files: &[super::analyzer_types::FocusFile],
) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for path in matched_files {
        if seen.insert(path.clone()) {
            out.push(path.clone());
        }
    }
    if let Some(fac) = facade {
        if seen.insert(fac.to_string()) {
            out.push(fac.to_string());
        }
    }
    for f in all_files {
        if out.len() >= MAX_KEY_FILES_PER_BLOCK {
            break;
        }
        if seen.insert(f.path.clone()) {
            out.push(f.path.clone());
        }
    }
    out.truncate(MAX_KEY_FILES_PER_BLOCK);
    out
}
