use super::schema_types::{
    is_safe_rel_path, is_valid_id, BlockSpec, BlockStatus, DocSpec, FlowSpec, ForbidTagRule,
    MatrixSpec, ProposalPayload, ProposalSpec, SchemaError, ZoneSpec,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn validate_zones(zones: &[ZoneSpec]) -> Result<BTreeSet<String>, SchemaError> {
    if zones.is_empty() {
        return Err(SchemaError::new("Minst en zon måste finnas i zones."));
    }
    let mut zone_map: BTreeMap<&str, &ZoneSpec> = BTreeMap::new();
    for z in zones {
        let id = z.id.trim();
        if id.is_empty() || z.name.trim().is_empty() {
            return Err(SchemaError::new("Varje zon måste ha icke-tomt id och name."));
        }
        if zone_map.insert(id, z).is_some() {
            return Err(SchemaError::new(format!("Duplicerat zon-id: '{id}'.")));
        }
    }
    for z in zones {
        for dep in &z.allowed_deps {
            let dep_id = dep.trim();
            if dep_id == z.id.trim() {
                return Err(SchemaError::new(format!(
                    "Zon '{}' får inte bero på sig själv.",
                    z.id
                )));
            }
            if !zone_map.contains_key(dep_id) {
                return Err(SchemaError::new(format!(
                    "Zon '{}' pekar på okänd beroendezon '{dep_id}'.",
                    z.id
                )));
            }
        }
    }

    // DFS-cykelkontroll över zoner (0 = obesökt, 1 = pågår, 2 = klar)
    let mut state: BTreeMap<&str, u8> = BTreeMap::new();
    let mut stack: Vec<&str> = Vec::new();
    for &zid in zone_map.keys() {
        if state.get(zid).copied().unwrap_or(0) == 0 {
            dfs_zone_cycle(zid, &zone_map, &mut state, &mut stack)?;
        }
    }
    Ok(zone_map.keys().map(|k| (*k).to_string()).collect())
}

fn dfs_zone_cycle<'a>(
    node: &'a str,
    zone_map: &BTreeMap<&'a str, &'a ZoneSpec>,
    state: &mut BTreeMap<&'a str, u8>,
    stack: &mut Vec<&'a str>,
) -> Result<(), SchemaError> {
    state.insert(node, 1);
    stack.push(node);
    if let Some(zone) = zone_map.get(node) {
        for dep in &zone.allowed_deps {
            let dep_id = dep.trim();
            match state.get(dep_id).copied().unwrap_or(0) {
                1 => {
                    let pos = stack.iter().position(|&s| s == dep_id).unwrap_or(0);
                    let mut cycle: Vec<&str> = stack[pos..].to_vec();
                    cycle.push(dep_id);
                    return Err(SchemaError::new(format!(
                        "Cirkelberoende mellan zoner: {}",
                        cycle.join(" -> ")
                    )));
                }
                0 => dfs_zone_cycle(dep_id, zone_map, state, stack)?,
                _ => {}
            }
        }
    }
    stack.pop();
    state.insert(node, 2);
    Ok(())
}

pub(super) fn validate_blocks(
    blocks: &[BlockSpec],
    zone_ids: &BTreeSet<String>,
) -> Result<BTreeSet<String>, SchemaError> {
    let mut block_ids = BTreeSet::new();
    for b in blocks {
        let id = b.id.trim();
        if id.is_empty() || b.summary.trim().is_empty() {
            return Err(SchemaError::new(
                "Varje byggkloss måste ha icke-tomt id och summary.",
            ));
        }
        if !block_ids.insert(id.to_string()) {
            return Err(SchemaError::new(format!("Duplicerat kloss-id: '{id}'.")));
        }
        if !zone_ids.contains(b.zone.trim()) {
            return Err(SchemaError::new(format!(
                "Byggkloss '{id}' refererar till okänd zon '{}'.",
                b.zone
            )));
        }
        if b.status != BlockStatus::Planned
            && (b.paths.is_empty() || b.paths.iter().any(|p| p.trim().is_empty()))
        {
            return Err(SchemaError::new(format!(
                "Byggkloss '{id}' måste ha minst en giltig sökväg i paths."
            )));
        }
        for p in &b.paths {
            if !is_safe_rel_path(p) {
                return Err(SchemaError::new(format!(
                    "Byggkloss '{id}' har ogiltig relativ sökväg '{}'.",
                    p
                )));
            }
        }
        if let Some(facade) = &b.facade {
            if facade.trim().is_empty() || !is_safe_rel_path(facade) {
                return Err(SchemaError::new(format!(
                    "Byggkloss '{id}' har ogiltig facade '{}'.",
                    facade
                )));
            }
        }
    }
    Ok(block_ids)
}

pub(super) fn validate_flows(
    flows: &[FlowSpec],
    block_ids: &BTreeSet<String>,
) -> Result<(), SchemaError> {
    let mut flow_ids = BTreeSet::new();
    for f in flows {
        let id = f.id.trim();
        if id.is_empty() || f.name.trim().is_empty() || f.trigger.trim().is_empty() {
            return Err(SchemaError::new(
                "Varje flöde måste ha icke-tomt id, name och trigger.",
            ));
        }
        if !flow_ids.insert(id.to_string()) {
            return Err(SchemaError::new(format!("Duplicerat flödes-id: '{id}'.")));
        }
        for step in &f.steps {
            if step.action.trim().is_empty() {
                return Err(SchemaError::new(format!(
                    "Flöde '{id}' innehåller ett steg utan action."
                )));
            }
            if !block_ids.contains(step.block.trim()) {
                return Err(SchemaError::new(format!(
                    "Flöde '{id}' pekar på okänd kloss '{}'.",
                    step.block
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn validate_matrices(
    matrices: &[MatrixSpec],
    block_ids: &BTreeSet<String>,
) -> Result<(), SchemaError> {
    let mut matrix_ids = BTreeSet::new();
    for m in matrices {
        let id = m.id.trim();
        if id.is_empty() || m.name.trim().is_empty() {
            return Err(SchemaError::new(
                "Varje matris måste ha icke-tomt id och name.",
            ));
        }
        if !matrix_ids.insert(id.to_string()) {
            return Err(SchemaError::new(format!("Duplicerat matris-id: '{id}'.")));
        }
        for (key, cell) in &m.cells {
            let (r, c) = parse_matrix_key(key, id)?;
            if r >= m.rows.len() || c >= m.cols.len() {
                return Err(SchemaError::new(format!(
                    "Matris '{id}' har cell '{key}' utanför rad-/kolumngräns."
                )));
            }
            if cell.expect.trim().is_empty() {
                return Err(SchemaError::new(format!(
                    "Matris '{id}' cell '{key}' saknar expect."
                )));
            }
            if !block_ids.contains(cell.owner.trim()) {
                return Err(SchemaError::new(format!(
                    "Matris '{id}' cell '{key}' pekar på okänd ägarkloss '{}'.",
                    cell.owner
                )));
            }
        }
    }
    Ok(())
}

fn parse_matrix_key(key: &str, matrix_id: &str) -> Result<(usize, usize), SchemaError> {
    let mut parts = key.split(':');
    let (Some(r_str), Some(c_str), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(SchemaError::new(format!(
            "Ogiltig matrisnyckel '{key}' i '{matrix_id}' (förväntar 'rad:kolumn')."
        )));
    };
    if !r_str.bytes().all(|b| b.is_ascii_digit())
        || !c_str.bytes().all(|b| b.is_ascii_digit())
        || r_str.is_empty()
        || c_str.is_empty()
    {
        return Err(SchemaError::new(format!(
            "Ogiltig matrisnyckel '{key}' i '{matrix_id}'."
        )));
    }
    let r = r_str
        .parse::<usize>()
        .map_err(|_| SchemaError::new(format!("Ogiltigt radindex i '{key}'.")))?;
    let c = c_str
        .parse::<usize>()
        .map_err(|_| SchemaError::new(format!("Ogiltigt kolumnindex i '{key}'.")))?;
    Ok((r, c))
}

pub(super) fn validate_docs(
    docs: &[DocSpec],
    block_ids: &BTreeSet<String>,
) -> Result<(), SchemaError> {
    let mut doc_ids = BTreeSet::new();
    for d in docs {
        let id = d.id.trim();
        let path = d.path.trim();
        if id.is_empty() || path.is_empty() || d.title.trim().is_empty() || d.summary.trim().is_empty() {
            return Err(SchemaError::new(
                "Varje dokument i docs måste ha icke-tomt id, path, title och summary.",
            ));
        }
        if !doc_ids.insert(id.to_string()) {
            return Err(SchemaError::new(format!("Duplicerat dokument-id: '{id}'.")));
        }
        if !is_safe_rel_path(path) {
            return Err(SchemaError::new(format!(
                "Dokument '{id}' har ogiltig relativ sökväg '{}'.",
                d.path
            )));
        }
        for bid in &d.blocks {
            let trimmed = bid.trim();
            if !block_ids.contains(trimmed) {
                return Err(SchemaError::new(format!(
                    "Dokument '{id}' pekar på okänd byggkloss '{trimmed}'."
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn validate_exclude_paths(paths: &[String]) -> Result<(), SchemaError> {
    for p in paths {
        let norm = super::schema_types::normalize_rel_path(p);
        if !is_safe_rel_path(p) || norm == "." || norm == "**" {
            return Err(SchemaError::new(format!(
                "meta.exclude_paths innehåller ogiltig relativ sökväg '{p}'."
            )));
        }
        globset::GlobBuilder::new(&norm)
            .literal_separator(true)
            .build()
            .map_err(|e| {
                SchemaError::new(format!(
                    "meta.exclude_paths innehåller ogiltigt globmönster '{p}': {e}"
                ))
            })?;
    }
    Ok(())
}

pub(super) fn validate_rejected_paths(paths: &[String]) -> Result<(), SchemaError> {
    for p in paths {
        if !is_safe_rel_path(p) {
            return Err(SchemaError::new(format!(
                "rules.rejected_paths innehåller ogiltig relativ sökväg '{}'.",
                p
            )));
        }
    }
    Ok(())
}

pub(super) fn validate_allow_duplicate_symbols(items: &[String]) -> Result<(), SchemaError> {
    for s in items {
        if s.trim().is_empty() {
            return Err(SchemaError::new(
                "rules.allow_duplicate_symbols får inte innehålla tomma poster.",
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_allow_duplicate_pairs(items: &[String]) -> Result<(), SchemaError> {
    for item in items {
        if super::schema_dupes::normalize_allow_duplicate_pair_key(item).is_none() {
            return Err(SchemaError::new(format!(
                "Ogiltig post i rules.allow_duplicate_pairs '{item}': ange '<scope>::<fn>' eller '<scopeA>::<fnA> <-> <scopeB>::<fnB>'."
            )));
        }
    }
    Ok(())
}

pub(super) fn validate_allow_unused(items: &[String]) -> Result<(), SchemaError> {
    for item in items {
        if super::schema_types::normalize_allow_unused_key(item).is_none() {
            return Err(SchemaError::new(format!(
                "Ogiltig post i rules.allow_unused '{item}': ange en säker relativ filsökväg, 'kloss::symbol' eller ett symbolnamn utan mellanslag."
            )));
        }
    }
    Ok(())
}

pub(super) fn validate_ignored_cycles(items: &[String]) -> Result<(), SchemaError> {
    for item in items {
        if super::schema_types::normalize_cycle_key(item).is_none() {
            return Err(SchemaError::new(format!(
                "Ogiltig cirkel i rules.ignored_cycles '{}': ange säkra relativa sökvägar avgränsade med ' -> ' (t.ex. 'a.rs -> b.rs -> a.rs').",
                item
            )));
        }
    }
    Ok(())
}

pub(super) fn validate_sql_allowed_tags(items: &[String]) -> Result<(), SchemaError> {
    for tag in items {
        if tag.trim().is_empty() {
            return Err(SchemaError::new(
                "rules.sql_allowed_tags får inte innehålla tomma taggar.",
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_includes(paths: &[String]) -> Result<(), SchemaError> {
    for p in paths {
        if !is_safe_rel_path(p) {
            return Err(SchemaError::new(format!(
                "includes innehåller ogiltig relativ sökväg '{}'.",
                p
            )));
        }
    }
    Ok(())
}

pub(super) fn validate_forbid_tag_rules(rules: &[ForbidTagRule]) -> Result<(), SchemaError> {
    for rule in rules {
        if rule.from_tag.trim().is_empty()
            || rule.to_tags.is_empty()
            || rule.to_tags.iter().any(|t| t.trim().is_empty())
        {
            return Err(SchemaError::new(
                "forbid_tag_deps kräver giltig from_tag och minst en to_tag.",
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_proposal(p: &ProposalSpec) -> Result<(), SchemaError> {
    if p.schema_version != 1 {
        return Err(SchemaError::new(format!(
            "Stödjer bara schema_version == 1 i förslag (fick {}).",
            p.schema_version
        )));
    }
    if !is_valid_id(&p.id) || p.id.trim() != p.id {
        return Err(SchemaError::new(format!(
            "Ogiltigt förslags-id '{}': använd bara bokstäver, siffror, '_' eller '-'.",
            p.id
        )));
    }
    match &p.payload {
        ProposalPayload::BlockAdd { block } => {
            if !is_valid_id(&block.id) || block.zone.trim().is_empty() || block.summary.trim().is_empty() {
                return Err(SchemaError::new(
                    "Förslagets byggkloss kräver giltigt id, zone och summary.",
                ));
            }
            if block.status != BlockStatus::Planned && block.paths.is_empty() {
                return Err(SchemaError::new(
                    "Aktiv/utgående byggkloss i förslag kräver minst en sökväg i paths.",
                ));
            }
            for pat in &block.paths {
                if !is_safe_rel_path(pat) {
                    return Err(SchemaError::new(format!(
                        "Förslagets byggkloss har ogiltig sökväg '{pat}'."
                    )));
                }
            }
            if let Some(facade) = &block.facade {
                if facade.trim().is_empty() || !is_safe_rel_path(facade) {
                    return Err(SchemaError::new(format!(
                        "Förslagets byggkloss har ogiltig facade '{facade}'."
                    )));
                }
            }
        }
        ProposalPayload::DriftMap { path, block } => {
            if !is_safe_rel_path(path) || !is_valid_id(block) {
                return Err(SchemaError::new(
                    "drift_map-förslag kräver giltig relativ sökväg och giltigt block-id.",
                ));
            }
        }
        ProposalPayload::MatrixSet {
            matrix,
            cell,
            expect,
            owner,
            test,
            ..
        } => {
            if !is_valid_id(matrix)
                || cell.trim().is_empty()
                || expect.trim().is_empty()
                || !is_valid_id(owner)
            {
                return Err(SchemaError::new(
                    "matrix_set-förslag kräver giltigt matrix-id, cell, expect och owner.",
                ));
            }
            if let Some(t) = test {
                if !is_safe_rel_path(t) {
                    return Err(SchemaError::new(format!(
                        "matrix_set-förslag har ogiltig test-sökväg '{t}'."
                    )));
                }
            }
        }
        ProposalPayload::AllowDuplicate { symbol } => {
            if symbol.trim().is_empty() || symbol.contains(char::is_whitespace) {
                return Err(SchemaError::new(
                    "allow_duplicate-förslag kräver ett icke-tomt symbolnamn utan mellanslag.",
                ));
            }
        }
        ProposalPayload::LearningAdd {
            block,
            rule,
            doc_path,
        } => {
            if !is_valid_id(block) || rule.trim().is_empty() {
                return Err(SchemaError::new(
                    "learning_add-förslag kräver giltigt block-id och icke-tom regeltext.",
                ));
            }
            if let Some(dp) = doc_path {
                if !is_safe_rel_path(dp) || !dp.to_ascii_lowercase().ends_with(".md") {
                    return Err(SchemaError::new(format!(
                        "learning_add-förslag har ogiltig Markdown-sökväg '{dp}'."
                    )));
                }
            }
        }
    }
    Ok(())
}
