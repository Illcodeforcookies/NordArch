use crate::schema::{
    normalize_allow_duplicate_pair_key, split_identifier_words, FunctionFingerprint, DUPE_SKETCH_K,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DupeMatchKind {
    Exact,
    Structural,
    Hybrid,
}

pub fn qualified_fn_name(fp: &FunctionFingerprint) -> String {
    match fp.owner_type.as_deref() {
        Some(owner) if !owner.is_empty() => format!("{owner}.{}", fp.name),
        _ => fp.name.clone(),
    }
}

pub(super) fn dupe_lang_id(lang: &str) -> Option<u8> {
    match lang {
        "rust" => Some(1),
        "python" => Some(2),
        "csharp" => Some(3),
        "typescript" | "javascript" => Some(4),
        _ => None,
    }
}

pub(super) fn score_pair_fast(
    a: &FunctionFingerprint,
    b: &FunctionFingerprint,
    threshold_pct: u8,
) -> Option<(u8, u8, DupeMatchKind)> {
    if a.is_dispatch_table && b.is_dispatch_table {
        return None;
    }
    let min_tok = a.token_count.min(b.token_count);
    let max_tok = a.token_count.max(b.token_count).max(1);
    let struct_pct = kmv_jaccard_pct(&a.sketch, &b.sketch);

    let mut best: Option<(u8, DupeMatchKind)> = None;

    if a.exact_hash == b.exact_hash && a.token_count == b.token_count {
        best = Some((100, DupeMatchKind::Exact));
    }

    if min_tok.saturating_mul(100) >= max_tok.saturating_mul(55) && struct_pct >= threshold_pct {
        best = pick_best(best, (struct_pct, DupeMatchKind::Structural));
    }

    if a.param_count == b.param_count && struct_pct >= 20 {
        let shared_len = sorted_intersection_len(&a.call_targets, &b.call_targets);
        if shared_len >= 2 {
            let union_calls = a.call_targets.len() + b.call_targets.len() - shared_len;
            let call_pct = round_ratio_pct(shared_len, union_calls);
            let a_words = split_identifier_words(&a.name);
            let b_words = split_identifier_words(&b.name);
            let name_overlap = sorted_intersection_len(&a_words, &b_words);
            let name_min = a_words.len().min(b_words.len()).max(1);
            let name_overlap_pct = round_ratio_pct(name_overlap, name_min);
            let has_concrete_shape = a.shape.contains(['s', 'n', 'b', 'c', 'o', 'u']);
            let shape_eq = !a.shape.is_empty() && a.shape == b.shape;

            let strong_domain =
                shared_len >= 3 && call_pct >= 75 && name_overlap >= 1 && struct_pct >= 20;
            let medium_domain = call_pct >= 60
                && struct_pct >= 40
                && (name_overlap >= 1 || (call_pct >= 75 && shape_eq && has_concrete_shape));

            if strong_domain || medium_domain {
                let shape_pct: u32 = if shape_eq && has_concrete_shape {
                    100
                } else if shape_eq {
                    75
                } else {
                    0
                };
                let base = (u32::from(call_pct) * 50
                    + shape_pct * 20
                    + u32::from(struct_pct) * 20
                    + u32::from(name_overlap_pct) * 10
                    + 50)
                    / 100;
                let bonus = if shared_len >= 4 && call_pct == 100 && name_overlap >= 1 {
                    8
                } else if shared_len >= 3 && call_pct >= 80 && name_overlap >= 1 {
                    6
                } else {
                    0
                };
                let hybrid_pct = (base + bonus).min(91) as u8;
                if hybrid_pct >= threshold_pct {
                    best = pick_best(best, (hybrid_pct, DupeMatchKind::Hybrid));
                }
            }
        }
    }

    let (sim_pct, kind) = best?;
    Some((sim_pct, struct_pct, kind))
}

fn pick_best(
    cur: Option<(u8, DupeMatchKind)>,
    cand: (u8, DupeMatchKind),
) -> Option<(u8, DupeMatchKind)> {
    match cur {
        None => Some(cand),
        Some(prev) => {
            if cand.0 > prev.0 || (cand.0 == prev.0 && kind_rank(cand.1) > kind_rank(prev.1)) {
                Some(cand)
            } else {
                Some(prev)
            }
        }
    }
}

fn kind_rank(kind: DupeMatchKind) -> u8 {
    match kind {
        DupeMatchKind::Exact => 3,
        DupeMatchKind::Structural => 2,
        DupeMatchKind::Hybrid => 1,
    }
}

fn kmv_jaccard_pct(a: &[u32], b: &[u32]) -> u8 {
    if a.is_empty() && b.is_empty() {
        return 0;
    }
    let (mut i, mut j, mut union, mut inter) = (0usize, 0usize, 0usize, 0usize);
    while union < DUPE_SKETCH_K && (i < a.len() || j < b.len()) {
        match (a.get(i), b.get(j)) {
            (Some(&va), Some(&vb)) if va == vb => {
                i += 1;
                j += 1;
                union += 1;
                inter += 1;
            }
            (Some(&va), Some(&vb)) if va < vb => {
                i += 1;
                union += 1;
            }
            (Some(_), Some(_)) => {
                j += 1;
                union += 1;
            }
            (Some(_), None) => {
                i += 1;
                union += 1;
            }
            (None, Some(_)) => {
                j += 1;
                union += 1;
            }
            (None, None) => break,
        }
    }
    round_ratio_pct(inter, union)
}

pub(super) fn sorted_intersection(a: &[String], b: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                out.push(a[i].clone());
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    out
}

fn sorted_intersection_len(a: &[String], b: &[String]) -> usize {
    let (mut i, mut j, mut count) = (0usize, 0usize, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                count += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    count
}

fn round_ratio_pct(num: usize, den: usize) -> u8 {
    if den == 0 {
        return 0;
    }
    (((num as u64) * 100 + (den as u64) / 2) / (den as u64)).min(100) as u8
}

pub(super) fn build_canonical_pair_key(
    a_block: Option<&str>,
    a_path: &str,
    a_qname: &str,
    b_block: Option<&str>,
    b_path: &str,
    b_qname: &str,
) -> String {
    let sa = a_block.unwrap_or(a_path);
    let sb = b_block.unwrap_or(b_path);
    let raw = format!("{sa}::{a_qname} <-> {sb}::{b_qname}");
    normalize_allow_duplicate_pair_key(&raw).unwrap_or(raw)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn is_pair_allowed(
    allow_set: &BTreeSet<&str>,
    a_block: Option<&str>,
    a_path: &str,
    a_qname: &str,
    b_block: Option<&str>,
    b_path: &str,
    b_qname: &str,
    block_pair_key: &str,
) -> bool {
    if allow_set.is_empty() {
        return false;
    }
    if allow_set.contains(block_pair_key) {
        return true;
    }
    let path_pair = format!("{a_path}::{a_qname} <-> {b_path}::{b_qname}");
    if let Some(norm) = normalize_allow_duplicate_pair_key(&path_pair) {
        if allow_set.contains(norm.as_str()) {
            return true;
        }
    }
    [
        a_block.map(|bid| format!("{bid}::{a_qname}")),
        b_block.map(|bid| format!("{bid}::{b_qname}")),
        Some(format!("{a_path}::{a_qname}")),
        Some(format!("{b_path}::{b_qname}")),
    ]
    .iter()
    .flatten()
    .any(|k| allow_set.contains(k.as_str()))
}
