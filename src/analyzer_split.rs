use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{tr, Lang};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SplitGroup {
    pub id: String,
    pub suggested_name: String,
    pub files: Vec<String>,
    pub internal_edges: usize,
    pub external_edges: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SplitReport {
    pub block_id: String,
    pub file_count: usize,
    pub can_split: bool,
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reason_args: BTreeMap<String, String>,
    pub cut_edges: usize,
    pub total_internal_edges: usize,
    pub groups: Vec<SplitGroup>,
}

pub fn compute_block_split(
    analysis: &ArchitectureAnalysis,
    block_id: &str,
    target_groups: usize,
) -> Result<SplitReport, AnalyzerError> {
    let bid = block_id.trim();
    if !analysis.spec.blocks.iter().any(|b| b.id == bid) {
        return Err(AnalyzerError::new(tr(
            Lang::En,
            "err.unknown_block",
            &[("block", bid)],
        )));
    }
    let k = target_groups.clamp(2, 4);

    let mut files: Vec<String> = analysis
        .files
        .iter()
        .filter(|f| f.block_id.as_deref() == Some(bid))
        .map(|f| f.path.clone())
        .collect();
    files.sort();
    files.dedup();
    let file_count = files.len();

    if file_count < 2 {
        return Ok(SplitReport {
            block_id: bid.to_string(),
            file_count,
            can_split: false,
            reason: Some(tr(Lang::En, "split.reason_too_few", &[])),
            reason_key: Some("split.reason_too_few".to_string()),
            reason_args: BTreeMap::new(),
            cut_edges: 0,
            total_internal_edges: 0,
            groups: Vec::new(),
        });
    }
    if file_count < k {
        let f_str = file_count.to_string();
        let g_str = k.to_string();
        let mut reason_args = BTreeMap::new();
        reason_args.insert("files".to_string(), f_str.clone());
        reason_args.insert("groups".to_string(), g_str.clone());
        return Ok(SplitReport {
            block_id: bid.to_string(),
            file_count,
            can_split: false,
            reason: Some(tr(
                Lang::En,
                "split.reason_need_more",
                &[("files", &f_str), ("groups", &g_str)],
            )),
            reason_key: Some("split.reason_need_more".to_string()),
            reason_args,
            cut_edges: 0,
            total_internal_edges: 0,
            groups: Vec::new(),
        });
    }

    let path_to_idx: BTreeMap<&str, usize> = files
        .iter()
        .enumerate()
        .map(|(i, p)| (p.as_str(), i))
        .collect();

    let mut directed_edges: BTreeSet<(usize, usize)> = BTreeSet::new();
    for edge in &analysis.file_edges {
        if let (Some(&u), Some(&v)) = (
            path_to_idx.get(edge.from.as_str()),
            path_to_idx.get(edge.to.as_str()),
        ) {
            if u != v {
                directed_edges.insert((u, v));
            }
        }
    }

    let mut adj: Vec<BTreeMap<usize, usize>> = vec![BTreeMap::new(); file_count];
    for &(u, v) in &directed_edges {
        *adj[u].entry(v).or_insert(0) += 1;
        *adj[v].entry(u).or_insert(0) += 1;
    }
    let total_internal_edges = directed_edges.len();

    let mut raw_groups = connected_components(file_count, &adj);
    while raw_groups.len() > k {
        merge_smallest_pair(&mut raw_groups, &adj);
    }
    while raw_groups.len() < k {
        let split_pos = raw_groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.len() >= 2)
            .max_by(|(_, a), (_, b)| a.len().cmp(&b.len()).then_with(|| b[0].cmp(&a[0])))
            .map(|(idx, _)| idx);
        let Some(pos) = split_pos else {
            break;
        };
        let target = raw_groups.remove(pos);
        let (ga, gb) = bisect_group_min_cut(&target, &adj);
        raw_groups.push(ga);
        raw_groups.push(gb);
    }

    for g in &mut raw_groups {
        g.sort();
    }
    raw_groups.sort_by(|a, b| a[0].cmp(&b[0]));

    let mut node_group = vec![0usize; file_count];
    for (gid, g) in raw_groups.iter().enumerate() {
        for &u in g {
            node_group[u] = gid;
        }
    }

    let mut group_internal = vec![0usize; raw_groups.len()];
    let mut group_external = vec![0usize; raw_groups.len()];
    let mut cut_edges = 0usize;
    for &(u, v) in &directed_edges {
        let (gu, gv) = (node_group[u], node_group[v]);
        if gu == gv { group_internal[gu] += 1; } else {
            cut_edges += 1;
            group_external[gu] += 1;
            group_external[gv] += 1;
        }
    }
    let group_paths: Vec<Vec<String>> = raw_groups
        .iter()
        .map(|g| g.iter().map(|&idx| files[idx].clone()).collect())
        .collect();
    let suggested_names = suggest_group_names(&group_paths);
    let groups = group_paths
        .into_iter()
        .enumerate()
        .map(|(idx, g_files)| SplitGroup {
            id: format!("{bid}_part{}", idx + 1),
            suggested_name: suggested_names[idx].clone(),
            files: g_files,
            internal_edges: group_internal[idx],
            external_edges: group_external[idx],
        })
        .collect();
    Ok(SplitReport { block_id: bid.to_string(), file_count, can_split: true, reason: None, reason_key: None, reason_args: BTreeMap::new(), cut_edges, total_internal_edges, groups })
}

fn connected_components(n: usize, adj: &[BTreeMap<usize, usize>]) -> Vec<Vec<usize>> {
    let mut visited = vec![false; n];
    let mut comps = Vec::new();
    for start in 0..n {
        if visited[start] {
            continue;
        }
        let mut queue = VecDeque::new();
        queue.push_back(start);
        visited[start] = true;
        let mut comp = Vec::new();
        while let Some(u) = queue.pop_front() {
            comp.push(u);
            for &v in adj[u].keys() {
                if !visited[v] {
                    visited[v] = true;
                    queue.push_back(v);
                }
            }
        }
        comp.sort();
        comps.push(comp);
    }
    comps.sort_by(|a, b| a[0].cmp(&b[0]));
    comps
}

fn merge_smallest_pair(groups: &mut Vec<Vec<usize>>, adj: &[BTreeMap<usize, usize>]) {
    groups.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a[0].cmp(&b[0])));
    let smallest = groups.remove(0);
    let mut best_idx = 0usize;
    let mut best_key = (0usize, usize::MAX, usize::MAX);
    for (idx, cand) in groups.iter().enumerate() {
        let mut shared = 0usize;
        for &u in &smallest {
            for &v in cand {
                shared += adj[u].get(&v).copied().unwrap_or(0);
            }
        }
        // Föredra hög delad koppling, annars minsta grupp och lägst index (deterministiskt).
        let key = (shared, usize::MAX - cand.len(), usize::MAX - cand[0]);
        if idx == 0 || key > best_key {
            best_key = key;
            best_idx = idx;
        }
    }
    groups[best_idx].extend(smallest);
    groups[best_idx].sort();
}

fn bisect_group_min_cut(nodes: &[usize], adj: &[BTreeMap<usize, usize>]) -> (Vec<usize>, Vec<usize>) {
    if nodes.len() <= 2 {
        return (vec![nodes[0]], vec![nodes[1]]);
    }
    let node_set: BTreeSet<usize> = nodes.iter().copied().collect();
    let degrees: BTreeMap<usize, usize> = nodes
        .iter()
        .map(|&u| {
            let d: usize = adj[u]
                .iter()
                .filter(|(v, _)| node_set.contains(v))
                .map(|(_, w)| *w)
                .sum();
            (u, d)
        })
        .collect();

    let mut seeds: Vec<(usize, usize)> = Vec::new();
    let min_deg_node = *nodes
        .iter()
        .min_by_key(|&&u| (degrees[&u], u))
        .unwrap_or(&nodes[0]);
    let far1 = bfs_farthest(min_deg_node, &node_set, adj);
    let far2 = bfs_farthest(far1, &node_set, adj);
    push_seed(&mut seeds, far1, far2);
    push_seed(&mut seeds, min_deg_node, far1);
    push_seed(&mut seeds, nodes[0], nodes[nodes.len() - 1]);

    // Lägg även till bästa ej-grannpar med högst gradsumma som kandidatfrö.
    let mut best_non_adj: Option<((usize, usize), usize)> = None;
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            let (u, v) = (nodes[i], nodes[j]);
            let w = adj[u].get(&v).copied().unwrap_or(0);
            if w == 0 {
                let score = degrees[&u] + degrees[&v];
                if best_non_adj.is_none_or(|((_, _), prev)| score > prev) {
                    best_non_adj = Some(((u, v), score));
                }
            }
        }
    }
    if let Some(((u, v), _)) = best_non_adj {
        push_seed(&mut seeds, u, v);
    }

    type PartitionCandidate = (Vec<usize>, Vec<usize>, (usize, usize, usize));
    let mut best_partition: Option<PartitionCandidate> = None;
    for (s, t) in seeds {
        let (mut a, mut b) = greedy_grow(nodes, &node_set, adj, s, t);
        refine_swaps(&mut a, &mut b, adj);
        a.sort();
        b.sort();
        if a[0] > b[0] {
            std::mem::swap(&mut a, &mut b);
        }
        let cut = compute_cut_weight(&a, &b, adj);
        let diff = a.len().abs_diff(b.len());
        let score = (cut, diff, a[0]);
        if best_partition.as_ref().is_none_or(|(_, _, prev)| score < *prev) {
            best_partition = Some((a, b, score));
        }
    }

    match best_partition {
        Some((a, b, _)) => (a, b),
        None => {
            let mid = nodes.len() / 2;
            (nodes[..mid].to_vec(), nodes[mid..].to_vec())
        }
    }
}

fn push_seed(seeds: &mut Vec<(usize, usize)>, u: usize, v: usize) {
    if u == v {
        return;
    }
    let pair = if u < v { (u, v) } else { (v, u) };
    if !seeds.contains(&pair) {
        seeds.push(pair);
    }
}

fn bfs_farthest(start: usize, allowed: &BTreeSet<usize>, adj: &[BTreeMap<usize, usize>]) -> usize {
    let mut dist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut q = VecDeque::new();
    dist.insert(start, 0);
    q.push_back(start);
    let mut best = (0usize, start);
    while let Some(u) = q.pop_front() {
        let d = dist[&u];
        if (d, usize::MAX - u) > (best.0, usize::MAX - best.1) {
            best = (d, u);
        }
        for &v in adj[u].keys() {
            if allowed.contains(&v) && !dist.contains_key(&v) {
                dist.insert(v, d + 1);
                q.push_back(v);
            }
        }
    }
    best.1
}

fn greedy_grow(
    nodes: &[usize],
    _node_set: &BTreeSet<usize>,
    adj: &[BTreeMap<usize, usize>],
    seed_a: usize,
    seed_b: usize,
) -> (Vec<usize>, Vec<usize>) {
    let mut side_a: BTreeSet<usize> = BTreeSet::new();
    let mut side_b: BTreeSet<usize> = BTreeSet::new();
    side_a.insert(seed_a);
    side_b.insert(seed_b);

    let mut remaining: Vec<usize> = nodes
        .iter()
        .copied()
        .filter(|&u| u != seed_a && u != seed_b)
        .collect();

    while !remaining.is_empty() {
        let mut best_pos = 0usize;
        let mut best_to_a = true;
        let mut best_key: (isize, usize, usize) = (isize::MIN, 0, usize::MAX);

        for (pos, &u) in remaining.iter().enumerate() {
            let wa = weight_to_set(u, &side_a, adj) as isize;
            let wb = weight_to_set(u, &side_b, adj) as isize;
            let (gain, to_a) = if wa > wb {
                (wa - wb, true)
            } else if wb > wa {
                (wb - wa, false)
            } else {
                (0, side_a.len() <= side_b.len())
            };
            let target_len = if to_a { side_a.len() } else { side_b.len() };
            let key = (gain, usize::MAX - target_len, usize::MAX - u);
            if pos == 0 || key > best_key {
                best_key = key;
                best_pos = pos;
                best_to_a = to_a;
            }
        }

        let chosen = remaining.remove(best_pos);
        if best_to_a {
            side_a.insert(chosen);
        } else {
            side_b.insert(chosen);
        }
    }

    (side_a.into_iter().collect(), side_b.into_iter().collect())
}

fn refine_swaps(a: &mut Vec<usize>, b: &mut Vec<usize>, adj: &[BTreeMap<usize, usize>]) {
    let mut set_a: BTreeSet<usize> = a.iter().copied().collect();
    let mut set_b: BTreeSet<usize> = b.iter().copied().collect();
    let max_passes = a.len() + b.len();

    for _ in 0..max_passes {
        let mut best_move: Option<(usize, bool, isize, usize)> = None;
        for (from_a, src, dst) in [(true, &set_a, &set_b), (false, &set_b, &set_a)] {
            if src.len() <= 1 { continue; }
            let old_diff = src.len().abs_diff(dst.len());
            for &u in src {
                let delta = weight_to_set(u, dst, adj) as isize - weight_to_set(u, src, adj) as isize;
                let new_diff = (src.len() - 1).abs_diff(dst.len() + 1);
                if delta > 0 || (delta == 0 && new_diff < old_diff) {
                    let key = (delta, usize::MAX - new_diff, usize::MAX - u);
                    if best_move.is_none_or(|(bu, _, bd, bdiff)| key > (bd, usize::MAX - bdiff, usize::MAX - bu)) {
                        best_move = Some((u, from_a, delta, new_diff));
                    }
                }
            }
        }
        let Some((u, from_a, _, _)) = best_move else { break; };
        if from_a { set_a.remove(&u); set_b.insert(u); } else { set_b.remove(&u); set_a.insert(u); }
    }
    *a = set_a.into_iter().collect();
    *b = set_b.into_iter().collect();
}

fn weight_to_set(u: usize, set: &BTreeSet<usize>, adj: &[BTreeMap<usize, usize>]) -> usize {
    adj[u]
        .iter()
        .filter(|(v, _)| *v != &u && set.contains(v))
        .map(|(_, w)| *w)
        .sum()
}

fn compute_cut_weight(a: &[usize], b: &[usize], adj: &[BTreeMap<usize, usize>]) -> usize {
    let set_b: BTreeSet<usize> = b.iter().copied().collect();
    a.iter().map(|&u| weight_to_set(u, &set_b, adj)).sum()
}

fn suggest_group_names(group_paths: &[Vec<String>]) -> Vec<String> {
    let mut raw_names = Vec::with_capacity(group_paths.len());
    let mut all_dirs: BTreeSet<String> = BTreeSet::new();
    for g in group_paths {
        if let Some(dir) = common_dir(g) {
            all_dirs.insert(dir);
        }
    }

    let mut used = BTreeMap::<String, usize>::new();
    for (idx, g) in group_paths.iter().enumerate() {
        let dir_cand = common_dir(g).filter(|d| !d.is_empty() && all_dirs.len() > 1);
        let prefix_cand = common_stem_prefix(g).filter(|p| p.len() >= 3);
        let token_cand = most_common_stem_token(g);

        let base = dir_cand
            .and_then(|d| d.rsplit('/').next().map(sanitize_name))
            .or_else(|| prefix_cand.map(|p| sanitize_name(&p)))
            .or_else(|| token_cand.map(|t| sanitize_name(&t)))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("group_{}", idx + 1));

        let count = used.entry(base.clone()).or_insert(0);
        *count += 1;
        let final_name = if *count == 1 {
            base
        } else {
            format!("{base}_{}", *count)
        };
        raw_names.push(final_name);
    }
    raw_names
}

fn common_dir(paths: &[String]) -> Option<String> {
    let first = paths.first()?;
    let mut prefix: Vec<&str> = first
        .rsplit_once('/')
        .map(|(d, _)| d.split('/').filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    for p in &paths[1..] {
        let segs: Vec<&str> = p
            .rsplit_once('/')
            .map(|(d, _)| d.split('/').filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let len = prefix.iter().zip(segs.iter()).take_while(|(a, b)| a == b).count();
        prefix.truncate(len);
    }
    (!prefix.is_empty()).then(|| prefix.join("/"))
}

fn file_stem(path: &str) -> String {
    let fname = path.rsplit('/').next().unwrap_or(path);
    fname.split('.').next().unwrap_or(fname).to_ascii_lowercase()
}

fn common_stem_prefix(paths: &[String]) -> Option<String> {
    let first = file_stem(paths.first()?);
    let mut prefix = first;
    for p in &paths[1..] {
        let s = file_stem(p);
        let len = prefix
            .chars()
            .zip(s.chars())
            .take_while(|(a, b)| a == b)
            .count();
        prefix = prefix.chars().take(len).collect();
    }
    let trimmed = prefix.trim_end_matches(['_', '-']);
    (trimmed.len() >= 3).then(|| trimmed.to_string())
}

fn most_common_stem_token(paths: &[String]) -> Option<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for p in paths {
        let stem = file_stem(p);
        for tok in stem.split(['_', '-']).filter(|t| t.len() >= 3) {
            if matches!(tok, "mod" | "lib" | "src" | "index" | "util" | "utils" | "helper" | "helpers") {
                continue;
            }
            *counts.entry(tok.to_string()).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .max_by(|(ka, va), (kb, vb)| va.cmp(vb).then_with(|| kb.cmp(ka)))
        .map(|(k, _)| k)
}

fn sanitize_name(raw: &str) -> String {
    raw.to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}
