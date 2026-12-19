use super::analyzer_cycle_cut::collect_referenced_symbols;
use super::analyzer_refs::contract_kind_str;
use super::analyzer_rules::{
    check_facade_bypass, check_forbid_tag_deps, check_zone_dep, entry_file_in_block,
};
use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{BlockSpec, ObservedFile, ZoneSpec};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EdgeSymbolHit {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_line: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EdgeFileLink {
    pub from_file: String,
    pub to_file: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via_reexport: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<EdgeSymbolHit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub violations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EdgeDetailReport {
    pub project: String,
    pub from_block: String,
    pub from_zone: String,
    pub to_block: String,
    pub to_zone: String,
    pub exists: bool,
    pub has_violation: bool,
    pub redundant: bool,
    pub in_cycle: bool,
    pub file_link_count: usize,
    pub symbol_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub violation_reasons: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<EdgeFileLink>,
}

pub fn compute_edge_detail(
    analysis: &ArchitectureAnalysis,
    from_block_id: &str,
    to_block_id: &str,
) -> Result<EdgeDetailReport, AnalyzerError> {
    let from_id = from_block_id.trim();
    let to_id = to_block_id.trim();
    if from_id.is_empty() || to_id.is_empty() {
        return Err(AnalyzerError::new(
            "Ange både källkloss och målkloss (A -> B).",
        ));
    }
    if from_id == to_id {
        return Err(AnalyzerError::new(format!(
            "Källkloss och målkloss kan inte vara samma ('{from_id}')."
        )));
    }

    let block_map: BTreeMap<&str, &BlockSpec> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b))
        .collect();
    let from_block = block_map
        .get(from_id)
        .copied()
        .ok_or_else(|| AnalyzerError::new(format!("Okänd byggkloss: '{from_id}'.")))?;
    let to_block = block_map
        .get(to_id)
        .copied()
        .ok_or_else(|| AnalyzerError::new(format!("Okänd byggkloss: '{to_id}'.")))?;

    let zone_map: BTreeMap<&str, &ZoneSpec> = analysis
        .spec
        .zones
        .iter()
        .map(|z| (z.id.as_str(), z))
        .collect();
    let file_map: BTreeMap<&str, &ObservedFile> = analysis
        .files
        .iter()
        .map(|f| (f.path.as_str(), f))
        .collect();

    let mut cycle_pairs: BTreeSet<(&str, &str)> = BTreeSet::new();
    for cyc in &analysis.cycles {
        for pair in cyc.windows(2) {
            cycle_pairs.insert((pair[0].as_str(), pair[1].as_str()));
        }
    }

    let zone_violation = check_zone_dep(&zone_map, from_block, to_block);
    let tag_violations = check_forbid_tag_deps(&analysis.spec, from_block, to_block);

    let mut raw_links: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for edge in &analysis.file_edges {
        if file_map
            .get(edge.from.as_str())
            .and_then(|f| f.block_id.as_deref())
            != Some(from_id)
        {
            continue;
        }
        if file_map
            .get(edge.to.as_str())
            .and_then(|f| f.block_id.as_deref())
            == Some(to_id)
        {
            insert_shortest_via(&mut raw_links, &edge.from, &edge.to, edge.via_reexport.clone());
        }
        for (idx, mid) in edge.via_reexport.iter().enumerate() {
            if file_map
                .get(mid.as_str())
                .and_then(|f| f.block_id.as_deref())
                == Some(to_id)
            {
                let prefix = edge.via_reexport[..idx].to_vec();
                insert_shortest_via(&mut raw_links, &edge.from, mid, prefix);
            }
        }
    }

    let mut reason_set: BTreeSet<String> = BTreeSet::new();
    let mut unique_symbols: BTreeSet<String> = BTreeSet::new();
    let mut links: Vec<EdgeFileLink> = Vec::with_capacity(raw_links.len());

    for ((from_file, to_file), via_reexport) in raw_links {
        let u_file = file_map.get(from_file.as_str()).copied();
        let v_file = file_map.get(to_file.as_str()).copied();
        let sym_names = collect_referenced_symbols(u_file, v_file);
        let mut symbols = Vec::with_capacity(sym_names.len());
        for name in sym_names {
            unique_symbols.insert(name.clone());
            let (kind, to_line) = lookup_symbol_meta(v_file, &name);
            symbols.push(EdgeSymbolHit {
                name,
                kind,
                to_line,
            });
        }

        let mut violations: BTreeSet<String> = BTreeSet::new();
        if let Some(zv) = &zone_violation {
            violations.insert(zv.rule.to_string());
            reason_set.insert(format!(
                "{from_id}[{}] -> {to_id}[{}]: {}",
                from_block.zone, to_block.zone, zv.detail
            ));
        }
        for tv in &tag_violations {
            violations.insert(tv.rule.to_string());
            reason_set.insert(format!("{from_id} -> {to_id}: {}", tv.detail));
        }
        let entry = entry_file_in_block(&via_reexport, &to_file, &file_map, to_id);
        if let Some(fv) = check_facade_bypass(Some(from_id), to_block, entry) {
            violations.insert(fv.rule.to_string());
            reason_set.insert(format!("{from_file} kringgår fasaden i '{to_id}': {}", fv.detail));
        }
        if cycle_pairs.contains(&(from_file.as_str(), to_file.as_str())) {
            violations.insert("cycle".to_string());
        }

        links.push(EdgeFileLink {
            from_file,
            to_file,
            via_reexport,
            symbols,
            violations: violations.into_iter().collect(),
        });
    }

    links.sort_by(|a, b| {
        (a.violations.is_empty(), &a.from_file, &a.to_file).cmp(&(
            b.violations.is_empty(),
            &b.from_file,
            &b.to_file,
        ))
    });

    let exists = !links.is_empty();
    let in_cycle = links
        .iter()
        .any(|l| l.violations.iter().any(|v| v == "cycle"));
    if in_cycle {
        reason_set.insert("Cirkelberoende".to_string());
    }
    let redundant = analysis
        .block_edges
        .iter()
        .find(|e| e.from == from_id && e.to == to_id)
        .is_some_and(|e| e.redundant);
    let violation_reasons: Vec<String> = reason_set.into_iter().collect();
    let has_violation =
        !violation_reasons.is_empty() || in_cycle || links.iter().any(|l| !l.violations.is_empty());

    Ok(EdgeDetailReport {
        project: analysis.spec.meta.project.clone(),
        from_block: from_block.id.clone(),
        from_zone: from_block.zone.clone(),
        to_block: to_block.id.clone(),
        to_zone: to_block.zone.clone(),
        exists,
        has_violation,
        redundant,
        in_cycle,
        file_link_count: links.len(),
        symbol_count: unique_symbols.len(),
        violation_reasons,
        links,
    })
}

fn insert_shortest_via(
    map: &mut BTreeMap<(String, String), Vec<String>>,
    from_file: &str,
    to_file: &str,
    via: Vec<String>,
) {
    let key = (from_file.to_string(), to_file.to_string());
    match map.get(&key) {
        Some(existing) if existing.len() <= via.len() => {}
        _ => {
            map.insert(key, via);
        }
    }
}

fn lookup_symbol_meta(file: Option<&ObservedFile>, name: &str) -> (Option<String>, Option<usize>) {
    let Some(f) = file else {
        return (None, None);
    };
    for c in &f.contracts {
        if c.name == name {
            return (Some(contract_kind_str(c.kind).to_string()), Some(c.line));
        }
    }
    for c in &f.contracts {
        for m in &c.members {
            if m.name == name {
                return (Some(contract_kind_str(m.kind).to_string()), Some(m.line));
            }
        }
    }
    (None, None)
}
