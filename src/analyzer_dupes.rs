#[path = "analyzer_dupes_score.rs"]
mod analyzer_dupes_score;

use super::analyzer_matcher::{BlockMatcher, ExcludeMatcher};
use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{normalize_rel_path, splitmix64, ArchSpec, FunctionFingerprint, ObservedFile};
use analyzer_dupes_score::{
    build_canonical_pair_key, dupe_lang_id, is_pair_allowed, score_pair_fast, sorted_intersection,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub use analyzer_dupes_score::{qualified_fn_name, DupeMatchKind};

pub const DEFAULT_DUPE_THRESHOLD_PCT: u8 = 85;
pub const DEFAULT_DUPE_STRICT_THRESHOLD_PCT: u8 = 92;
pub const DEFAULT_DUPE_LIMIT: usize = 25;
const REVIEW_DUPES_LIMIT: usize = 10;
const SMALL_TARGET_FAST_PATH: usize = 32;
const MAX_BAND_BUCKET_FREQ: usize = 64;
const MAX_CALL_INDEX_FREQ: usize = 25;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DupeFnRef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    pub path: String,
    pub line: usize,
    pub end_line: usize,
    pub is_public: bool,
    pub token_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DupePair {
    pub similarity_pct: u8,
    pub structural_pct: u8,
    pub match_kind: DupeMatchKind,
    pub cross_block: bool,
    pub allow_key: String,
    pub source: DupeFnRef,
    pub existing: DupeFnRef,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared_calls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DupesReport {
    pub project: String,
    pub scope: String,
    pub threshold_pct: u8,
    pub strict_threshold_pct: u8,
    pub scanned_functions: usize,
    pub target_functions: usize,
    pub total_matches: usize,
    pub strict_matches: usize,
    pub allowed_skipped: usize,
    #[serde(default)]
    pub pairs: Vec<DupePair>,
}

pub struct DupesOptions<'a> {
    pub threshold_pct: u8,
    pub strict_threshold_pct: u8,
    pub zone_filter: Option<&'a str>,
    pub target_files: Option<&'a BTreeSet<String>>,
    pub baseline_unchanged: Option<&'a BTreeSet<(String, String, u64)>>,
    pub limit: usize,
}

struct IndexedFn<'a> {
    lang_id: u8,
    path: &'a str,
    block_id: Option<Cow<'a, str>>,
    zone_id: Option<&'a str>,
    qname: Cow<'a, str>,
    fp: &'a FunctionFingerprint,
    is_target: bool,
}

pub fn compute_dupes_report(
    analysis: &ArchitectureAnalysis,
    opts: &DupesOptions<'_>,
) -> Result<DupesReport, AnalyzerError> {
    compute_dupes_core(&analysis.spec, &analysis.files, None, None, opts)
}

pub fn compute_dupes_from_files(
    spec: &ArchSpec,
    raw_files: &[ObservedFile],
    opts: &DupesOptions<'_>,
) -> Result<DupesReport, AnalyzerError> {
    spec.validate()
        .map_err(|e| AnalyzerError::new(e.to_string()))?;
    let norm_spec = spec.normalized();
    let matcher = BlockMatcher::new(&norm_spec)?;
    let exclude = ExcludeMatcher::new(&norm_spec)?;
    compute_dupes_core(&norm_spec, raw_files, Some(&matcher), Some(&exclude), opts)
}

fn compute_dupes_core(
    spec: &ArchSpec,
    files: &[ObservedFile],
    matcher: Option<&BlockMatcher>,
    exclude: Option<&ExcludeMatcher>,
    opts: &DupesOptions<'_>,
) -> Result<DupesReport, AnalyzerError> {
    let norm_zone = opts.zone_filter.map(str::trim).filter(|s| !s.is_empty());
    if let Some(zf) = norm_zone {
        if !spec.zones.iter().any(|z| z.id == zf) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zf}'.")));
        }
    }

    let block_zone: BTreeMap<&str, &str> = spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b.zone.as_str()))
        .collect();

    let mut ordered_files: Vec<(&ObservedFile, Cow<'_, str>)> = files
        .iter()
        .filter_map(|f| {
            if f.functions.is_empty() {
                return None;
            }
            let norm_path = if exclude.is_some() {
                Cow::Owned(normalize_rel_path(&f.path))
            } else {
                Cow::Borrowed(f.path.as_str())
            };
            if exclude.is_some_and(|ex| ex.is_excluded(norm_path.as_ref())) {
                return None;
            }
            Some((f, norm_path))
        })
        .collect();
    if exclude.is_some() {
        ordered_files.sort_by(|a, b| a.1.cmp(&b.1));
    }

    let mut items: Vec<IndexedFn<'_>> = Vec::new();
    for (file, norm_path) in &ordered_files {
        let Some(lang_id) = file.language.as_deref().and_then(dupe_lang_id) else {
            continue;
        };
        let path_str = norm_path.as_ref();
        let block_id: Option<Cow<'_, str>> = match matcher {
            Some(m) => m.match_path(path_str).map(Cow::Owned),
            None => file.block_id.as_deref().map(Cow::Borrowed),
        };
        let zone_id = block_id
            .as_deref()
            .and_then(|bid| block_zone.get(bid).copied());
        let in_target_file = opts
            .target_files
            .is_none_or(|targets| targets.contains(path_str));

        for fp in &file.functions {
            let qname = qualified_fn_cow(fp);
            let unchanged_in_base = opts.baseline_unchanged.is_some_and(|base| {
                base.contains(&(path_str.to_string(), qname.to_string(), fp.exact_hash))
            });
            let is_target = in_target_file
                && !unchanged_in_base
                && norm_zone.is_none_or(|zf| zone_id == Some(zf));
            items.push(IndexedFn {
                lang_id,
                path: path_str,
                block_id: block_id.clone(),
                zone_id,
                qname,
                fp,
                is_target,
            });
        }
    }

    let scanned_functions = items.len();
    let target_functions = items.iter().filter(|it| it.is_target).count();
    let allow_set: BTreeSet<&str> = spec
        .rules
        .allow_duplicate_pairs
        .iter()
        .map(String::as_str)
        .collect();

    let mut pairs: Vec<DupePair> = Vec::new();
    let mut allowed_skipped = 0usize;

    if target_functions > 0 {
        let cand_pairs = if target_functions <= SMALL_TARGET_FAST_PATH {
            collect_small_target_pairs(&items)
        } else {
            collect_lsh_pairs(&items, opts.threshold_pct)
        };
        for (a_idx, b_idx) in cand_pairs {
            let a = &items[a_idx as usize];
            let b = &items[b_idx as usize];
            if a.lang_id != b.lang_id {
                continue;
            }
            let Some((sim_pct, struct_pct, match_kind)) =
                score_pair_fast(a.fp, b.fp, opts.threshold_pct)
            else {
                continue;
            };
            let (ordered_src, ordered_ex) = if a.is_target && !b.is_target {
                (a, b)
            } else if (!a.is_target && b.is_target)
                || (a.path, a.fp.line, a.qname.as_ref())
                    <= (b.path, b.fp.line, b.qname.as_ref())
            {
                (b, a)
            } else {
                (a, b)
            };
            let allow_key = build_canonical_pair_key(
                ordered_src.block_id.as_deref(),
                ordered_src.path,
                ordered_src.qname.as_ref(),
                ordered_ex.block_id.as_deref(),
                ordered_ex.path,
                ordered_ex.qname.as_ref(),
            );
            if is_pair_allowed(
                &allow_set,
                ordered_src.block_id.as_deref(),
                ordered_src.path,
                ordered_src.qname.as_ref(),
                ordered_ex.block_id.as_deref(),
                ordered_ex.path,
                ordered_ex.qname.as_ref(),
                &allow_key,
            ) {
                allowed_skipped += 1;
                continue;
            }
            let cross_block = match (&ordered_src.block_id, &ordered_ex.block_id) {
                (Some(x), Some(y)) => x != y,
                _ => ordered_src.path != ordered_ex.path,
            };
            let shared_calls =
                sorted_intersection(&ordered_src.fp.call_targets, &ordered_ex.fp.call_targets);
            pairs.push(DupePair {
                similarity_pct: sim_pct,
                structural_pct: struct_pct,
                match_kind,
                cross_block,
                allow_key,
                source: to_fn_ref(ordered_src),
                existing: to_fn_ref(ordered_ex),
                shared_calls,
            });
        }
    }

    pairs.sort_by(|a, b| {
        b.similarity_pct
            .cmp(&a.similarity_pct)
            .then_with(|| b.cross_block.cmp(&a.cross_block))
            .then_with(|| a.source.path.cmp(&b.source.path))
            .then_with(|| a.source.line.cmp(&b.source.line))
            .then_with(|| a.source.name.cmp(&b.source.name))
            .then_with(|| a.existing.path.cmp(&b.existing.path))
            .then_with(|| a.existing.line.cmp(&b.existing.line))
            .then_with(|| a.existing.name.cmp(&b.existing.name))
    });

    let total_matches = pairs.len();
    let strict_matches = pairs
        .iter()
        .filter(|p| p.similarity_pct >= opts.strict_threshold_pct)
        .count();
    pairs.truncate(opts.limit.max(1));

    let scope = match opts.target_files {
        Some(targets) if targets.len() == 1 => {
            targets.iter().next().cloned().unwrap_or_else(|| "all".to_string())
        }
        Some(targets) => format!("diff:{}", targets.len()),
        None => norm_zone
            .map(|z| format!("zone:{z}"))
            .unwrap_or_else(|| "all".to_string()),
    };

    Ok(DupesReport {
        project: spec.meta.project.clone(),
        scope,
        threshold_pct: opts.threshold_pct,
        strict_threshold_pct: opts.strict_threshold_pct,
        scanned_functions,
        target_functions,
        total_matches,
        strict_matches,
        allowed_skipped,
        pairs,
    })
}

pub(super) fn compute_dupes_for_review(
    base: &ArchitectureAnalysis,
    current: &ArchitectureAnalysis,
) -> Vec<DupePair> {
    let base_by_path: BTreeMap<&str, &ObservedFile> =
        base.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let mut baseline_unchanged: BTreeSet<(String, String, u64)> = BTreeSet::new();
    for f in &base.files {
        for fp in &f.functions {
            baseline_unchanged.insert((f.path.clone(), qualified_fn_name(fp), fp.exact_hash));
        }
    }

    let mut target_files: BTreeSet<String> = BTreeSet::new();
    for f in &current.files {
        if f.functions.is_empty() {
            continue;
        }
        let changed = match base_by_path.get(f.path.as_str()) {
            None => true,
            Some(bf) => bf.functions != f.functions,
        };
        if changed {
            target_files.insert(f.path.clone());
        }
    }
    if target_files.is_empty() {
        return Vec::new();
    }

    let opts = DupesOptions {
        threshold_pct: DEFAULT_DUPE_THRESHOLD_PCT,
        strict_threshold_pct: DEFAULT_DUPE_STRICT_THRESHOLD_PCT,
        zone_filter: None,
        target_files: Some(&target_files),
        baseline_unchanged: Some(&baseline_unchanged),
        limit: REVIEW_DUPES_LIMIT,
    };
    compute_dupes_report(current, &opts)
        .map(|r| r.pairs)
        .unwrap_or_default()
}

fn collect_small_target_pairs(items: &[IndexedFn<'_>]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for (src_idx, src) in items.iter().enumerate() {
        if !src.is_target {
            continue;
        }
        for (cand_idx, ex) in items.iter().enumerate() {
            if cand_idx == src_idx || src.lang_id != ex.lang_id {
                continue;
            }
            if ex.is_target && cand_idx < src_idx {
                continue;
            }
            let same_exact =
                src.fp.exact_hash == ex.fp.exact_hash && src.fp.token_count == ex.fp.token_count;
            let min_tok = src.fp.token_count.min(ex.fp.token_count);
            let max_tok = src.fp.token_count.max(ex.fp.token_count).max(1);
            let size_ok = min_tok.saturating_mul(100) >= max_tok.saturating_mul(55);
            let call_ok = src.fp.param_count == ex.fp.param_count
                && !src.fp.call_targets.is_empty()
                && !ex.fp.call_targets.is_empty();
            if same_exact || size_ok || call_ok {
                let (lo, hi) = if src_idx < cand_idx {
                    (src_idx as u32, cand_idx as u32)
                } else {
                    (cand_idx as u32, src_idx as u32)
                };
                out.push((lo, hi));
            }
        }
    }
    out
}

fn collect_lsh_pairs(items: &[IndexedFn<'_>], threshold_pct: u8) -> Vec<(u32, u32)> {
    let n = items.len();
    let use_band3 = threshold_pct >= 80;
    let mut exact_entries: Vec<(u64, u32)> = Vec::with_capacity(n);
    let mut band_entries: Vec<(u64, u32)> = Vec::with_capacity(n * 24);
    let mut call_entries: Vec<(u64, u32)> = Vec::with_capacity(n * 4);

    for (idx, it) in items.iter().enumerate() {
        let i = idx as u32;
        exact_entries.push((pack_lang_hash(it.lang_id, it.fp.exact_hash), i));
        let sk = &it.fp.sketch;
        if use_band3 {
            for win in sk.windows(3) {
                band_entries.push((mix_band3(it.lang_id, win[0], win[1], win[2]), i));
            }
        } else {
            for win in sk.windows(2) {
                band_entries.push((mix_band2(it.lang_id, win[0], win[1]), i));
            }
        }
        for call in &it.fp.call_targets {
            call_entries.push((hash_lang_call(it.lang_id, call), i));
        }
    }

    exact_entries.sort_unstable();
    band_entries.sort_unstable();
    call_entries.sort_unstable();

    let mut cand_pairs: Vec<(u32, u32)> = Vec::new();
    push_run_pairs(items, &exact_entries, usize::MAX, &mut cand_pairs);
    push_run_pairs(items, &band_entries, MAX_BAND_BUCKET_FREQ, &mut cand_pairs);
    push_run_pairs(items, &call_entries, MAX_CALL_INDEX_FREQ, &mut cand_pairs);
    cand_pairs.sort_unstable();
    cand_pairs.dedup();
    cand_pairs
}

fn push_run_pairs(
    items: &[IndexedFn<'_>],
    entries: &[(u64, u32)],
    max_run: usize,
    out: &mut Vec<(u32, u32)>,
) {
    let mut start = 0usize;
    while start < entries.len() {
        let key = entries[start].0;
        let mut end = start + 1;
        while end < entries.len() && entries[end].0 == key {
            end += 1;
        }
        let len = end - start;
        if len >= 2 && len <= max_run {
            for p in start..end {
                let a = entries[p].1;
                let a_target = items[a as usize].is_target;
                for &(_, b) in &entries[(p + 1)..end] {
                    if a != b && (a_target || items[b as usize].is_target) {
                        out.push(if a < b { (a, b) } else { (b, a) });
                    }
                }
            }
        }
        start = end;
    }
}

fn pack_lang_hash(lang_id: u8, exact_hash: u64) -> u64 {
    splitmix64(exact_hash ^ ((lang_id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)))
}

fn mix_band3(lang_id: u8, a: u32, b: u32, c: u32) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ (lang_id as u64);
    for v in [a, b, c] {
        h = h.wrapping_mul(0x0100_0000_01b3) ^ (v as u64);
    }
    splitmix64(h)
}

fn mix_band2(lang_id: u8, a: u32, b: u32) -> u64 {
    let h = (0xcbf2_9ce4_8422_2325u64 ^ (lang_id as u64)).wrapping_mul(0x0100_0000_01b3)
        ^ (((a as u64) << 32) | (b as u64));
    splitmix64(h)
}

fn hash_lang_call(lang_id: u8, call: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ (lang_id as u64);
    h = h.wrapping_mul(0x0100_0000_01b3);
    for &b in call.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn qualified_fn_cow(fp: &FunctionFingerprint) -> Cow<'_, str> {
    match fp.owner_type.as_deref() {
        Some(owner) if !owner.is_empty() => Cow::Owned(format!("{owner}.{}", fp.name)),
        _ => Cow::Borrowed(fp.name.as_str()),
    }
}

fn to_fn_ref(it: &IndexedFn<'_>) -> DupeFnRef {
    DupeFnRef {
        name: it.qname.to_string(),
        owner_type: it.fp.owner_type.clone(),
        block_id: it.block_id.as_deref().map(str::to_string),
        zone_id: it.zone_id.map(str::to_string),
        path: it.path.to_string(),
        line: it.fp.line,
        end_line: it.fp.end_line,
        is_public: it.fp.is_public,
        token_count: it.fp.token_count,
    }
}
