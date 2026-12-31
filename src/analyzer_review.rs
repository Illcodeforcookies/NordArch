use super::analyzer_diff::{compute_arch_diff, ArchDiffReport};
use super::analyzer_dupes::DupePair;
use super::analyzer_tests_map::compute_block_tests;
use super::analyzer_types::{ArchitectureAnalysis, BlockTestLink};
use crate::schema::{
    normalize_rel_path, normalize_signature, BlockSpec, ContractItem, ContractKind, ContractMember,
    ObservedFile, ObservedTestFile, Severity,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_REVIEW_SIG_CHARS: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewVerdict {
    Ok,
    Warn,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractChangeImpact {
    Breaking,
    Changed,
    Added,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractChangeKind {
    Removed,
    SignatureChanged,
    MemberRemoved,
    MemberChanged,
    MemberAdded,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractChangeEntry {
    pub block_id: String,
    pub path: String,
    pub symbol: String,
    #[serde(default)]
    pub member: Option<String>,
    pub kind: ContractKind,
    pub change: ContractChangeKind,
    pub impact: ContractChangeImpact,
    #[serde(default)]
    pub base_signature: Option<String>,
    #[serde(default)]
    pub current_signature: Option<String>,
    #[serde(default)]
    pub callers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewBlockTests {
    pub block_id: String,
    pub tests: Vec<BlockTestLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewReport {
    pub project: String,
    pub base_ref: String,
    pub verdict: ReviewVerdict,
    pub diff: ArchDiffReport,
    pub breaking_contract_count: usize,
    pub changed_contract_count: usize,
    pub added_contract_count: usize,
    #[serde(default)]
    pub contract_changes: Vec<ContractChangeEntry>,
    pub new_red_count: usize,
    pub new_yellow_count: usize,
    pub new_violating_edge_count: usize,
    #[serde(default)]
    pub touched_blocks: Vec<String>,
    #[serde(default)]
    pub affected_tests: Vec<ReviewBlockTests>,
    #[serde(default)]
    pub untested_touched_blocks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub duplicate_warnings: Vec<DupePair>,
}

type MembersKey = Vec<(String, ContractKind, String)>;

struct ScopedContract<'a> {
    path: &'a str,
    item: &'a ContractItem,
    norm_sig: String,
    members_key: MembersKey,
}

struct BaseBoundaryIndex<'a> {
    block_map: BTreeMap<&'a str, &'a BlockSpec>,
    block_callers: BTreeMap<&'a str, BTreeSet<&'a str>>,
    file_callers: BTreeMap<&'a str, BTreeSet<&'a str>>,
    block_refs: BTreeMap<&'a str, BTreeSet<&'a str>>,
}

impl<'a> BaseBoundaryIndex<'a> {
    fn build(base: &'a ArchitectureAnalysis) -> Self {
        let block_map = base.spec.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
        let file_block: BTreeMap<&str, &str> = base
            .files
            .iter()
            .filter_map(|f| f.block_id.as_deref().map(|bid| (f.path.as_str(), bid)))
            .collect();

        let mut block_callers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for edge in &base.block_edges {
            if edge.from != edge.to {
                block_callers.entry(edge.to.as_str()).or_default().insert(edge.from.as_str());
            }
        }

        let mut file_callers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for edge in &base.file_edges {
            let Some(&from_bid) = file_block.get(edge.from.as_str()) else { continue; };
            file_callers.entry(edge.to.as_str()).or_default().insert(from_bid);
            for via in &edge.via_reexport {
                file_callers.entry(via.as_str()).or_default().insert(from_bid);
            }
        }

        let mut block_refs: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for f in &base.files {
            if let Some(bid) = f.block_id.as_deref() {
                block_refs.entry(bid).or_default().extend(f.refs.iter().map(String::as_str));
            }
        }

        Self { block_map, block_callers, file_callers, block_refs }
    }

    fn callers_for_symbol(&self, block_id: &str, symbol: &str, def_paths: &BTreeSet<&str>) -> Vec<String> {
        let mut candidates: BTreeSet<&str> = BTreeSet::new();
        if let Some(set) = self.block_callers.get(block_id) {
            candidates.extend(set.iter().copied().filter(|&o| o != block_id));
        }
        for path in def_paths {
            if let Some(set) = self.file_callers.get(path) {
                candidates.extend(set.iter().copied().filter(|&o| o != block_id));
            }
        }
        candidates
            .into_iter()
            .filter(|other| self.block_refs.get(other).is_some_and(|refs| refs.contains(symbol)))
            .map(str::to_string)
            .collect()
    }

    fn is_public_boundary(
        &self,
        block_id: &str,
        symbol: &str,
        def_paths: &BTreeSet<&str>,
        callers: &[String],
    ) -> bool {
        if !callers.is_empty() {
            return true;
        }
        let Some(block) = self.block_map.get(block_id) else { return false; };
        if block.symbols.iter().any(|s| s == symbol) {
            return true;
        }
        block.facade.as_deref().is_some_and(|facade| {
            let norm_facade = normalize_rel_path(facade);
            def_paths.iter().any(|p| *p == norm_facade.as_str())
        })
    }
}

pub fn compute_review_report(
    base_ref: &str,
    base: &ArchitectureAnalysis,
    current: &ArchitectureAnalysis,
    current_tests: &[ObservedTestFile],
) -> ReviewReport {
    let diff = compute_arch_diff(base_ref, base, current);
    let base_groups = group_contracts(&base.files);
    let cur_groups = group_contracts(&current.files);
    let boundary = BaseBoundaryIndex::build(base);

    let all_keys: BTreeSet<&(String, String)> = base_groups.keys().chain(cur_groups.keys()).collect();
    let mut contract_changes = Vec::new();
    for key in all_keys {
        let base_list = base_groups.get(key).map(Vec::as_slice).unwrap_or(&[]);
        let cur_list = cur_groups.get(key).map(Vec::as_slice).unwrap_or(&[]);
        diff_symbol_group(&key.0, &key.1, base_list, cur_list, &boundary, &mut contract_changes);
    }

    contract_changes.sort_by(|a, b| {
        (a.impact, &a.block_id, &a.path, &a.symbol, &a.member)
            .cmp(&(b.impact, &b.block_id, &b.path, &b.symbol, &b.member))
    });

    let count_impact = |imp| contract_changes.iter().filter(|c| c.impact == imp).count();
    let breaking_contract_count = count_impact(ContractChangeImpact::Breaking);
    let changed_contract_count = count_impact(ContractChangeImpact::Changed);
    let added_contract_count = count_impact(ContractChangeImpact::Added);
    let canonical_block_regressions = diff
        .canonical_regressions
        .iter()
        .filter(|r| r.severity != crate::schema::CanonicalSeverity::Warn)
        .count();
    let canonical_warn_regressions = diff
        .canonical_regressions
        .len()
        .saturating_sub(canonical_block_regressions);
    let new_red_count = diff
        .findings_added
        .iter()
        .filter(|f| f.severity == Severity::Red)
        .count()
        + canonical_block_regressions;
    let new_yellow_count = diff
        .findings_added
        .iter()
        .filter(|f| f.severity == Severity::Yellow)
        .count()
        + canonical_warn_regressions;
    let new_violating_edge_count = diff.edges_added.iter().filter(|e| e.has_violation).count();

    let current_block_ids: BTreeSet<&str> = current.spec.blocks.iter().map(|b| b.id.as_str()).collect();
    let mut touched_set: BTreeSet<String> = BTreeSet::new();
    for bid in diff
        .blocks_added
        .iter()
        .map(String::as_str)
        .chain(diff.blocks_changed.iter().map(|b| b.id.as_str()))
        .chain(diff.edges_added.iter().map(|e| e.from.as_str()))
        .chain(contract_changes.iter().map(|c| c.block_id.as_str()))
        .chain(diff.findings_added.iter().filter_map(|f| f.block_id.as_deref()))
    {
        if current_block_ids.contains(bid) {
            touched_set.insert(bid.to_string());
        }
    }
    let cur_file_block: BTreeMap<&str, &str> = current
        .files
        .iter()
        .filter_map(|f| f.block_id.as_deref().map(|bid| (f.path.as_str(), bid)))
        .collect();
    for reg in &diff.canonical_regressions {
        if let Some(&bid) = cur_file_block.get(reg.path.as_str()) {
            touched_set.insert(bid.to_string());
        }
    }
    let touched_blocks: Vec<String> = touched_set.into_iter().collect();

    let tests_by_block = compute_block_tests(current, current_tests);
    let mut affected_tests = Vec::new();
    let mut untested_touched_blocks = Vec::new();
    for bid in &touched_blocks {
        let links = tests_by_block.get(bid).cloned().unwrap_or_default();
        if links.is_empty() {
            untested_touched_blocks.push(bid.clone());
        } else {
            affected_tests.push(ReviewBlockTests { block_id: bid.clone(), tests: links });
        }
    }

    let duplicate_warnings = super::analyzer_dupes::compute_dupes_for_review(base, current);

    let verdict = if new_red_count > 0 || new_violating_edge_count > 0 || breaking_contract_count > 0 {
        ReviewVerdict::Block
    } else if new_yellow_count > 0
        || changed_contract_count > 0
        || !diff.edges_added.is_empty()
        || !untested_touched_blocks.is_empty()
        || !duplicate_warnings.is_empty()
    {
        ReviewVerdict::Warn
    } else {
        ReviewVerdict::Ok
    };

    ReviewReport {
        project: current.spec.meta.project.clone(),
        base_ref: base_ref.to_string(),
        verdict,
        diff,
        breaking_contract_count,
        changed_contract_count,
        added_contract_count,
        contract_changes,
        new_red_count,
        new_yellow_count,
        new_violating_edge_count,
        touched_blocks,
        affected_tests,
        untested_touched_blocks,
        duplicate_warnings,
    }
}

fn norm_sig(raw: &str) -> String {
    normalize_signature(raw, MAX_REVIEW_SIG_CHARS)
        .replace("( ", "(")
        .replace(" ,", ",")
        .replace(" )", ")")
        .replace(",)", ")")
}

fn sigs_equal(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (a.strip_suffix('…'), b.strip_suffix('…')) {
        (Some(pa), Some(pb)) => {
            !pa.is_empty() && !pb.is_empty() && (pa.starts_with(pb) || pb.starts_with(pa))
        }
        (Some(pa), None) => !pa.is_empty() && b.starts_with(pa),
        (None, Some(pb)) => !pb.is_empty() && a.starts_with(pb),
        (None, None) => false,
    }
}

fn normalized_members_key(members: &[ContractMember]) -> MembersKey {
    let mut key: MembersKey = members
        .iter()
        .map(|m| (m.name.clone(), m.kind, norm_sig(&m.signature)))
        .collect();
    key.sort();
    key
}

fn group_contracts(files: &[ObservedFile]) -> BTreeMap<(String, String), Vec<ScopedContract<'_>>> {
    let mut groups: BTreeMap<(String, String), Vec<ScopedContract<'_>>> = BTreeMap::new();
    for f in files {
        let Some(bid) = f.block_id.as_deref() else { continue; };
        for item in &f.contracts {
            groups.entry((bid.to_string(), item.name.clone())).or_default().push(ScopedContract {
                path: f.path.as_str(),
                item,
                norm_sig: norm_sig(&item.signature),
                members_key: normalized_members_key(&item.members),
            });
        }
    }
    for list in groups.values_mut() {
        list.sort_by(|a, b| {
            (a.item.kind, &a.norm_sig, a.path, &a.members_key)
                .cmp(&(b.item.kind, &b.norm_sig, b.path, &b.members_key))
        });
    }
    groups
}

#[allow(clippy::too_many_arguments)]
fn make_change(
    block_id: &str,
    path: &str,
    symbol: &str,
    member: Option<&str>,
    kind: ContractKind,
    change: ContractChangeKind,
    impact: ContractChangeImpact,
    base_sig: Option<&str>,
    cur_sig: Option<&str>,
    callers: &[String],
) -> ContractChangeEntry {
    ContractChangeEntry {
        block_id: block_id.to_string(),
        path: path.to_string(),
        symbol: symbol.to_string(),
        member: member.map(str::to_string),
        kind,
        change,
        impact,
        base_signature: base_sig.map(str::to_string),
        current_signature: cur_sig.map(str::to_string),
        callers: callers.to_vec(),
    }
}

fn diff_symbol_group(
    block_id: &str,
    symbol: &str,
    base_list: &[ScopedContract<'_>],
    cur_list: &[ScopedContract<'_>],
    boundary: &BaseBoundaryIndex<'_>,
    out: &mut Vec<ContractChangeEntry>,
) {
    let def_paths: BTreeSet<&str> = base_list.iter().map(|c| c.path).collect();
    let callers = boundary.callers_for_symbol(block_id, symbol, &def_paths);
    let impact = if boundary.is_public_boundary(block_id, symbol, &def_paths, &callers) {
        ContractChangeImpact::Breaking
    } else {
        ContractChangeImpact::Changed
    };

    let (pairs, rem_base, rem_cur) = match_contracts(base_list, cur_list);
    for (bi, ci) in pairs {
        let (b, c) = (&base_list[bi], &cur_list[ci]);
        if b.item.kind != c.item.kind || !sigs_equal(&b.norm_sig, &c.norm_sig) {
            out.push(make_change(
                block_id, c.path, symbol, None, c.item.kind,
                ContractChangeKind::SignatureChanged, impact,
                Some(&b.norm_sig), Some(&c.norm_sig), &callers,
            ));
        }
        diff_members(block_id, c.path, symbol, &b.item.members, &c.item.members, impact, &callers, out);
    }
    for bi in rem_base {
        let b = &base_list[bi];
        out.push(make_change(
            block_id, b.path, symbol, None, b.item.kind,
            ContractChangeKind::Removed, impact,
            Some(&b.norm_sig), None, &callers,
        ));
    }
    for ci in rem_cur {
        let c = &cur_list[ci];
        out.push(make_change(
            block_id, c.path, symbol, None, c.item.kind,
            ContractChangeKind::Added, ContractChangeImpact::Added,
            None, Some(&c.norm_sig), &[],
        ));
    }
}

fn match_contracts(
    base_list: &[ScopedContract<'_>],
    cur_list: &[ScopedContract<'_>],
) -> (Vec<(usize, usize)>, Vec<usize>, Vec<usize>) {
    let mut base_used = vec![false; base_list.len()];
    let mut cur_used = vec![false; cur_list.len()];
    let mut pairs = Vec::new();

    // Prioritera samma fil före tvärfils-parning (bevarar ändå flytt inom samma kloss via steg 3–4).
    let passes = [
        (true, true),   // samma path, kind, norm_sig, members_key
        (true, false),  // samma path, kind, norm_sig
        (false, true),  // valfri path (flytt), kind, norm_sig, members_key
        (false, false), // valfri path (flytt), kind, norm_sig
    ];
    for (same_path, match_members) in passes {
        for (bi, b) in base_list.iter().enumerate() {
            if base_used[bi] {
                continue;
            }
            if let Some((ci, _)) = cur_list.iter().enumerate().find(|(ci, c)| {
                !cur_used[*ci]
                    && (!same_path || c.path == b.path)
                    && c.item.kind == b.item.kind
                    && sigs_equal(&c.norm_sig, &b.norm_sig)
                    && (!match_members || c.members_key == b.members_key)
            }) {
                base_used[bi] = true;
                cur_used[ci] = true;
                pairs.push((bi, ci));
            }
        }
    }

    // Ändrad signatur inom samma fil och samma typ av kontrakt.
    for (bi, b) in base_list.iter().enumerate() {
        if base_used[bi] {
            continue;
        }
        if let Some((ci, _)) = cur_list.iter().enumerate().find(|(ci, c)| {
            !cur_used[*ci] && c.path == b.path && c.item.kind == b.item.kind
        }) {
            base_used[bi] = true;
            cur_used[ci] = true;
            pairs.push((bi, ci));
        }
    }

    let rem_base: Vec<usize> = (0..base_list.len()).filter(|i| !base_used[*i]).collect();
    let rem_cur: Vec<usize> = (0..cur_list.len()).filter(|i| !cur_used[*i]).collect();
    // Tillåt tvärfils-parning endast vid entydig 1-mot-1-rest av samma typ för att undvika felparning.
    if rem_base.len() == 1
        && rem_cur.len() == 1
        && base_list[rem_base[0]].item.kind == cur_list[rem_cur[0]].item.kind
    {
        pairs.push((rem_base[0], rem_cur[0]));
        return (pairs, Vec::new(), Vec::new());
    }
    (pairs, rem_base, rem_cur)
}

fn group_members(members: &[ContractMember]) -> BTreeMap<&str, Vec<(ContractKind, String)>> {
    let mut map: BTreeMap<&str, Vec<(ContractKind, String)>> = BTreeMap::new();
    for m in members {
        map.entry(m.name.as_str()).or_default().push((m.kind, norm_sig(&m.signature)));
    }
    for list in map.values_mut() {
        list.sort();
    }
    map
}

#[allow(clippy::too_many_arguments)]
fn diff_members(
    block_id: &str,
    cur_path: &str,
    symbol: &str,
    base_members: &[ContractMember],
    cur_members: &[ContractMember],
    impact: ContractChangeImpact,
    callers: &[String],
    out: &mut Vec<ContractChangeEntry>,
) {
    let base_by_name = group_members(base_members);
    let mut cur_by_name = group_members(cur_members);

    for (name, b_list) in base_by_name {
        let c_list = cur_by_name.remove(name).unwrap_or_default();
        let mut b_used = vec![false; b_list.len()];
        let mut c_used = vec![false; c_list.len()];
        for (bi, b) in b_list.iter().enumerate() {
            if let Some((ci, _)) = c_list
                .iter()
                .enumerate()
                .find(|(ci, c)| !c_used[*ci] && c.0 == b.0 && sigs_equal(&c.1, &b.1))
            {
                b_used[bi] = true;
                c_used[ci] = true;
            }
        }
        let rem_b: Vec<usize> = (0..b_list.len()).filter(|i| !b_used[*i]).collect();
        let rem_c: Vec<usize> = (0..c_list.len()).filter(|i| !c_used[*i]).collect();
        let paired = rem_b.len().min(rem_c.len());

        for k in 0..paired {
            let ((_, b_sig), (c_kind, c_sig)) = (&b_list[rem_b[k]], &c_list[rem_c[k]]);
            out.push(make_change(
                block_id, cur_path, symbol, Some(name), *c_kind,
                ContractChangeKind::MemberChanged, impact,
                Some(b_sig), Some(c_sig), callers,
            ));
        }
        for &bi in &rem_b[paired..] {
            let (b_kind, b_sig) = &b_list[bi];
            out.push(make_change(
                block_id, cur_path, symbol, Some(name), *b_kind,
                ContractChangeKind::MemberRemoved, impact,
                Some(b_sig), None, callers,
            ));
        }
        for &ci in &rem_c[paired..] {
            let (c_kind, c_sig) = &c_list[ci];
            out.push(make_change(
                block_id, cur_path, symbol, Some(name), *c_kind,
                ContractChangeKind::MemberAdded, ContractChangeImpact::Added,
                None, Some(c_sig), &[],
            ));
        }
    }

    for (name, c_list) in cur_by_name {
        for (c_kind, c_sig) in c_list {
            out.push(make_change(
                block_id, cur_path, symbol, Some(name), c_kind,
                ContractChangeKind::MemberAdded, ContractChangeImpact::Added,
                None, Some(&c_sig), &[],
            ));
        }
    }
}
