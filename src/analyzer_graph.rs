use super::analyzer_types::TransitiveReduction;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) fn build_adjacency(edges: &[(String, String)]) -> BTreeMap<String, BTreeSet<String>> {
    let mut adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (u, v) in edges {
        adj.entry(u.clone()).or_default().insert(v.clone());
        adj.entry(v.clone()).or_default();
    }
    adj
}

pub(super) fn find_cycles(edges: &[(String, String)]) -> Vec<Vec<String>> {
    let adj = build_adjacency(edges);
    let sccs = tarjan_scc(&adj);
    let mut unique_cycles: BTreeSet<Vec<String>> = BTreeSet::new();

    for scc in sccs {
        if scc.len() == 1 {
            let only = &scc[0];
            if adj.get(only).is_some_and(|n| n.contains(only)) {
                unique_cycles.insert(vec![only.clone(), only.clone()]);
            }
            continue;
        }

        let scc_set: BTreeSet<&str> = scc.iter().map(String::as_str).collect();
        let mut covered: BTreeSet<&str> = BTreeSet::new();

        for start in &scc {
            if covered.contains(start.as_str()) {
                continue;
            }
            if let Some(cycle) = shortest_cycle_within(start, &adj, &scc_set) {
                for node in &cycle {
                    if let Some(&member) = scc_set.get(node.as_str()) {
                        covered.insert(member);
                    }
                }
                unique_cycles.insert(canonicalize_cycle(&cycle));
            }
        }
    }

    unique_cycles.into_iter().collect()
}

pub(super) fn compute_transitive_reduction(edges: &[(String, String)]) -> TransitiveReduction {
    let mut unique_edges: BTreeSet<(String, String)> = BTreeSet::new();
    for (u, v) in edges {
        if u != v {
            unique_edges.insert((u.clone(), v.clone()));
        }
    }
    let edge_vec: Vec<(String, String)> = unique_edges.iter().cloned().collect();
    let adj = build_adjacency(&edge_vec);

    let sccs = tarjan_scc(&adj);
    let mut scc_id: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, comp) in sccs.iter().enumerate() {
        for node in comp {
            scc_id.insert(node.as_str(), idx);
        }
    }

    // Bygg kondensations-DAG över SCC:er så transitiv reduktion alltid bevarar 100 % nåbarhet även med cykler.
    let mut dag_adj: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for idx in 0..sccs.len() {
        dag_adj.insert(idx, BTreeSet::new());
    }
    for (u, v) in &unique_edges {
        let su = scc_id[u.as_str()];
        let sv = scc_id[v.as_str()];
        if su != sv {
            dag_adj.entry(su).or_default().insert(sv);
        }
    }

    let mut reduced_edges = Vec::new();
    let mut redundant_edges = Vec::new();
    let mut kept_scc_pair: BTreeSet<(usize, usize)> = BTreeSet::new();

    for (u, v) in unique_edges {
        let su = scc_id[u.as_str()];
        let sv = scc_id[v.as_str()];
        // Bevara alltid kanter inuti en cirkel-komponent så problemkanter aldrig göms.
        if su == sv {
            reduced_edges.push((u, v));
            continue;
        }
        if has_alternate_dag_path(&dag_adj, su, sv) {
            redundant_edges.push((u, v));
        } else if kept_scc_pair.insert((su, sv)) {
            // Behåll den kanoniska (lexikografiskt första) kanten mellan (su, sv) för att bevara nåbarheten.
            reduced_edges.push((u, v));
        } else {
            redundant_edges.push((u, v));
        }
    }

    TransitiveReduction {
        reduced_edges,
        redundant_edges,
    }
}

pub(super) fn shortest_path(
    adj: &BTreeMap<String, BTreeSet<String>>,
    start: &str,
    goal: &str,
) -> Option<Vec<String>> {
    if start == goal {
        return Some(vec![start.to_string()]);
    }
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut parent: BTreeMap<String, String> = BTreeMap::new();
    let mut visited: BTreeSet<String> = BTreeSet::new();

    visited.insert(start.to_string());
    queue.push_back(start.to_string());

    while let Some(curr) = queue.pop_front() {
        let Some(neighbors) = adj.get(&curr) else {
            continue;
        };
        for next in neighbors {
            if !visited.insert(next.clone()) {
                continue;
            }
            parent.insert(next.clone(), curr.clone());
            if next == goal {
                let mut path = vec![goal.to_string()];
                let mut cur = goal.to_string();
                while let Some(prev) = parent.get(&cur) {
                    path.push(prev.clone());
                    if prev == start {
                        break;
                    }
                    cur = prev.clone();
                }
                path.reverse();
                return Some(path);
            }
            queue.push_back(next.clone());
        }
    }
    None
}

fn has_alternate_dag_path(dag: &BTreeMap<usize, BTreeSet<usize>>, su: usize, sv: usize) -> bool {
    let Some(neighbors) = dag.get(&su) else {
        return false;
    };
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut visited: BTreeSet<usize> = BTreeSet::new();
    visited.insert(su);

    for &next in neighbors {
        if next == sv {
            continue;
        }
        if visited.insert(next) {
            queue.push_back(next);
        }
    }

    while let Some(curr) = queue.pop_front() {
        if curr == sv {
            return true;
        }
        if let Some(nexts) = dag.get(&curr) {
            for &next in nexts {
                if next == sv {
                    return true;
                }
                if visited.insert(next) {
                    queue.push_back(next);
                }
            }
        }
    }
    false
}

fn shortest_cycle_within(
    start: &str,
    adj: &BTreeMap<String, BTreeSet<String>>,
    scc_set: &BTreeSet<&str>,
) -> Option<Vec<String>> {
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut parent: BTreeMap<String, String> = BTreeMap::new();
    let mut visited: BTreeSet<String> = BTreeSet::new();

    if let Some(neighbors) = adj.get(start) {
        for next in neighbors {
            if !scc_set.contains(next.as_str()) {
                continue;
            }
            if next == start {
                return Some(vec![start.to_string(), start.to_string()]);
            }
            if visited.insert(next.clone()) {
                parent.insert(next.clone(), start.to_string());
                queue.push_back(next.clone());
            }
        }
    }

    while let Some(curr) = queue.pop_front() {
        let Some(neighbors) = adj.get(&curr) else {
            continue;
        };
        for next in neighbors {
            if !scc_set.contains(next.as_str()) {
                continue;
            }
            if next == start {
                let mut chain = vec![start.to_string()];
                let mut cur = curr.clone();
                while cur != start {
                    chain.push(cur.clone());
                    let prev = parent.get(&cur)?;
                    cur = prev.clone();
                }
                chain.push(start.to_string());
                chain.reverse();
                return Some(chain);
            }
            if visited.insert(next.clone()) {
                parent.insert(next.clone(), curr.clone());
                queue.push_back(next.clone());
            }
        }
    }
    None
}

fn canonicalize_cycle(cycle: &[String]) -> Vec<String> {
    if cycle.len() <= 2 {
        return cycle.to_vec();
    }
    let body = &cycle[..cycle.len() - 1];
    let mut min_idx = 0usize;
    for i in 1..body.len() {
        if body[i] < body[min_idx] {
            min_idx = i;
        }
    }
    let mut out = Vec::with_capacity(body.len() + 1);
    out.extend_from_slice(&body[min_idx..]);
    out.extend_from_slice(&body[..min_idx]);
    out.push(body[min_idx].clone());
    out
}

// Iterativ Tarjan-SCC så även 500–10 000+ noder aldrig riskerar stack overflow.
fn tarjan_scc(adj: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    let nodes: Vec<&str> = adj.keys().map(String::as_str).collect();
    let node_to_idx: BTreeMap<&str, usize> =
        nodes.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    let adj_idx: Vec<Vec<usize>> = nodes
        .iter()
        .map(|&n| {
            adj.get(n)
                .map(|nbrs| {
                    nbrs.iter()
                        .filter_map(|w| node_to_idx.get(w.as_str()).copied())
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();

    let n = nodes.len();
    let mut index_counter = 0usize;
    let mut indices = vec![usize::MAX; n];
    let mut lowlink = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut tarjan_stack: Vec<usize> = Vec::new();
    let mut call_stack: Vec<(usize, usize)> = Vec::new();
    let mut sccs: Vec<Vec<String>> = Vec::new();

    for start in 0..n {
        if indices[start] != usize::MAX {
            continue;
        }
        indices[start] = index_counter;
        lowlink[start] = index_counter;
        index_counter += 1;
        tarjan_stack.push(start);
        on_stack[start] = true;
        call_stack.push((start, 0));

        while let Some((v, next_pos)) = call_stack.last_mut() {
            let v = *v;
            if *next_pos < adj_idx[v].len() {
                let w = adj_idx[v][*next_pos];
                *next_pos += 1;
                if indices[w] == usize::MAX {
                    indices[w] = index_counter;
                    lowlink[w] = index_counter;
                    index_counter += 1;
                    tarjan_stack.push(w);
                    on_stack[w] = true;
                    call_stack.push((w, 0));
                } else if on_stack[w] && indices[w] < lowlink[v] {
                    lowlink[v] = indices[w];
                }
            } else {
                call_stack.pop();
                if let Some(&(parent, _)) = call_stack.last() {
                    if lowlink[v] < lowlink[parent] {
                        lowlink[parent] = lowlink[v];
                    }
                }
                if lowlink[v] == indices[v] {
                    let mut comp = Vec::new();
                    while let Some(w) = tarjan_stack.pop() {
                        on_stack[w] = false;
                        comp.push(nodes[w].to_string());
                        if w == v {
                            break;
                        }
                    }
                    comp.sort();
                    sccs.push(comp);
                }
            }
        }
    }

    sccs.sort();
    sccs
}
