use super::analyzer_types::AnalyzerError;
use crate::schema::{
    is_safe_rel_path, is_valid_id, normalize_rel_path, ArchSpec, BlockSpec, BlockStatus, DocSpec,
    MatrixCell, MatrixSpec, ProposalPayload, ProposalSpec,
};
use globset::GlobBuilder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockAddInput {
    pub id: String,
    pub zone: String,
    #[serde(default)]
    pub status: Option<BlockStatus>,
    pub summary: String,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub facade: Option<String>,
    #[serde(default)]
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockUpdateInput {
    pub id: String,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub status: Option<BlockStatus>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub add_paths: Vec<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub facade: Option<String>,
    #[serde(default)]
    pub clear_facade: bool,
    #[serde(default)]
    pub symbols: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixSetInput {
    pub matrix: String,
    #[serde(default)]
    pub name: Option<String>,
    pub cell: String,
    #[serde(default)]
    pub row: Option<String>,
    #[serde(default)]
    pub col: Option<String>,
    pub expect: String,
    pub owner: String,
    #[serde(default)]
    pub test: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatchResult {
    pub action: String,
    pub target: String,
    pub detail: String,
    pub changed: bool,
}

pub fn apply_block_add(
    spec: &ArchSpec,
    input: &BlockAddInput,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let id = input.id.trim();
    if !is_valid_id(id) {
        return Err(AnalyzerError::new(format!(
            "Ogiltigt kloss-id '{}': använd bokstäver, siffror, '_' eller '-'.",
            input.id
        )));
    }
    let zone = input.zone.trim();
    if !spec.zones.iter().any(|z| z.id == zone) {
        return Err(AnalyzerError::new(format!("Okänd zon '{zone}'.")));
    }
    if spec.blocks.iter().any(|b| b.id == id) {
        return Err(AnalyzerError::new(format!("Byggkloss '{id}' finns redan i arch.json.")));
    }
    let status = input.status.unwrap_or(BlockStatus::Planned);
    let summary = input.summary.trim();
    if summary.is_empty() {
        return Err(AnalyzerError::new("summary får inte vara tomt."));
    }
    let paths: Vec<String> = input
        .paths
        .iter()
        .map(|raw| require_safe_norm_path(raw, "relativ sökväg"))
        .collect::<Result<_, _>>()?;
    if status != BlockStatus::Planned && paths.is_empty() {
        return Err(AnalyzerError::new(
            "Aktiv eller utgående byggkloss kräver minst en sökväg i paths.",
        ));
    }
    let facade = match input.facade.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(require_safe_norm_path(raw, "facade-sökväg")?),
        None => None,
    };

    let mut next = spec.clone();
    next.blocks.push(BlockSpec {
        id: id.to_string(),
        zone: zone.to_string(),
        status,
        tags: clean_list(&input.tags),
        summary: summary.to_string(),
        paths,
        facade,
        symbols: clean_list(&input.symbols),
    });

    finalize_patch(next, "block_add", id, format!("zone={zone} status={}", status_name(status)), true)
}

pub fn apply_block_update(
    spec: &ArchSpec,
    input: &BlockUpdateInput,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let id = input.id.trim();
    if id.is_empty() {
        return Err(AnalyzerError::new("Saknar kloss-id för uppdatering."));
    }
    let has_any_change = input.zone.is_some()
        || input.status.is_some()
        || input.summary.is_some()
        || !input.add_paths.is_empty()
        || input.tags.is_some()
        || input.facade.is_some()
        || input.clear_facade
        || input.symbols.is_some();
    if !has_any_change {
        return Err(AnalyzerError::new("Inga ändringar angivna för `block update`."));
    }
    if input.clear_facade && input.facade.is_some() {
        return Err(AnalyzerError::new("Kan inte kombinera --facade och --clear-facade."));
    }

    let mut next = spec.clone();
    let Some(block) = next.blocks.iter_mut().find(|b| b.id == id) else {
        return Err(AnalyzerError::new(format!("Okänd byggkloss '{id}'.")));
    };

    if let Some(zone) = input.zone.as_deref().map(str::trim) {
        if !spec.zones.iter().any(|z| z.id == zone) {
            return Err(AnalyzerError::new(format!("Okänd zon '{zone}'.")));
        }
        block.zone = zone.to_string();
    }
    if let Some(status) = input.status {
        block.status = status;
    }
    if let Some(summary) = input.summary.as_deref().map(str::trim) {
        if summary.is_empty() {
            return Err(AnalyzerError::new("summary får inte vara tomt."));
        }
        block.summary = summary.to_string();
    }
    for raw in &input.add_paths {
        let norm = require_safe_norm_path(raw, "relativ sökväg")?;
        if !block.paths.contains(&norm) {
            block.paths.push(norm);
        }
    }
    if let Some(tags) = &input.tags {
        block.tags = clean_list(tags);
    }
    if input.clear_facade {
        block.facade = None;
    } else if let Some(raw_facade) = input.facade.as_deref().map(str::trim) {
        block.facade = Some(require_safe_norm_path(raw_facade, "facade-sökväg")?);
    }
    if let Some(symbols) = &input.symbols {
        block.symbols = clean_list(symbols);
    }

    let changed = next.normalized() != spec.normalized();
    let detail = if changed { "updated" } else { "unchanged" };
    finalize_patch(next, "block_update", id, detail.to_string(), changed)
}

pub fn apply_drift_approve_file(
    spec: &ArchSpec,
    file_path: &str,
    block_id: &str,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let norm_path = require_safe_norm_path(file_path, "relativ sökväg")?;
    let bid = block_id.trim();
    let mut next = spec.clone();

    let Some(block) = next.blocks.iter_mut().find(|b| b.id == bid) else {
        return Err(AnalyzerError::new(format!("Okänd byggkloss '{bid}'.")));
    };
    let mut changed = false;
    if !block.paths.iter().any(|p| normalize_rel_path(p) == norm_path) {
        block.paths.push(norm_path.clone());
        changed = true;
    }
    let prev_rej = next.rules.rejected_paths.len();
    next.rules.rejected_paths.retain(|p| normalize_rel_path(p) != norm_path);
    if next.rules.rejected_paths.len() != prev_rej {
        changed = true;
    }

    finalize_patch(next, "drift_approve", &norm_path, format!("block={bid}"), changed)
}

pub fn apply_drift_reject_file(
    spec: &ArchSpec,
    file_path: &str,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let norm_path = require_safe_norm_path(file_path, "relativ sökväg")?;
    if let Some(existing_bid) = find_matching_block_id(spec, &norm_path)? {
        return Err(AnalyzerError::new(format!(
            "Fil '{norm_path}' matchar redan byggklossen '{existing_bid}' och kan inte avslås som drift."
        )));
    }

    let mut next = spec.clone();
    let already = next.rules.rejected_paths.iter().any(|p| normalize_rel_path(p) == norm_path);
    if !already {
        next.rules.rejected_paths.push(norm_path.clone());
    }
    let detail = if already { "already_rejected" } else { "rejected" };
    finalize_patch(next, "drift_reject", &norm_path, detail.to_string(), !already)
}

pub fn apply_matrix_set(
    spec: &ArchSpec,
    input: &MatrixSetInput,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let matrix_id = input.matrix.trim();
    if !is_valid_id(matrix_id) {
        return Err(AnalyzerError::new(format!("Ogiltigt matris-id '{}'.", input.matrix)));
    }
    let owner = input.owner.trim();
    if !spec.blocks.iter().any(|b| b.id == owner) {
        return Err(AnalyzerError::new(format!("Okänd ägarkloss '{owner}'.")));
    }
    let expect = input.expect.trim();
    if expect.is_empty() {
        return Err(AnalyzerError::new("expect får inte vara tomt."));
    }
    let test = match input.test.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(require_safe_norm_path(raw, "test-sökväg")?),
        None => None,
    };

    let mut next = spec.clone();
    let pos = next.matrices.iter().position(|m| m.id == matrix_id);
    let matrix = match pos {
        Some(idx) => &mut next.matrices[idx],
        None => {
            let m_name = input.name.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(matrix_id);
            next.matrices.push(MatrixSpec {
                id: matrix_id.to_string(),
                name: m_name.to_string(),
                rows: Vec::new(),
                cols: Vec::new(),
                cells: BTreeMap::new(),
            });
            next.matrices.last_mut().expect("nyss inlagd matris")
        }
    };

    let (r_tok, c_tok) = split_cell_tokens(&input.cell)?;
    let r_idx = resolve_axis_index(r_tok, &mut matrix.rows, input.row.as_deref(), "rad")?;
    let c_idx = resolve_axis_index(c_tok, &mut matrix.cols, input.col.as_deref(), "kolumn")?;
    let cell_key = format!("{r_idx}:{c_idx}");
    matrix.cells.insert(cell_key.clone(), MatrixCell { expect: expect.to_string(), owner: owner.to_string(), test });

    let changed = next.normalized() != spec.normalized();
    finalize_patch(next, "matrix_set", &format!("{matrix_id}[{cell_key}]"), format!("owner={owner}"), changed)
}

pub fn apply_allow_duplicate(spec: &ArchSpec, symbol: &str) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let sym = symbol.trim();
    if sym.is_empty() || sym.contains(char::is_whitespace) {
        return Err(AnalyzerError::new("allow_duplicate kräver ett icke-tomt symbolnamn utan mellanslag."));
    }
    let mut next = spec.clone();
    let already = next.rules.allow_duplicate_symbols.iter().any(|s| s.trim() == sym);
    if !already {
        next.rules.allow_duplicate_symbols.push(sym.to_string());
    }
    let detail = if already { "already_allowed" } else { "allowed" };
    finalize_patch(next, "allow_duplicate", sym, detail.to_string(), !already)
}

pub fn apply_ignored_cycle_toggle(
    spec: &ArchSpec,
    raw_cycle: &str,
    ignore: bool,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let key = crate::schema::normalize_cycle_key(raw_cycle).ok_or_else(|| {
        AnalyzerError::new(format!(
            "Ogiltig cirkelnyckel '{raw_cycle}': ange relativa filsökvägar avgränsade med ' -> '."
        ))
    })?;
    let mut next = spec.normalized();
    let before = next.rules.ignored_cycles.clone();
    if ignore {
        if !next.rules.ignored_cycles.contains(&key) {
            next.rules.ignored_cycles.push(key.clone());
        }
    } else {
        next.rules.ignored_cycles.retain(|c| c != &key);
    }
    let changed = next.normalized().rules.ignored_cycles != before;
    let action = if ignore { "cycle_ignore" } else { "cycle_restore" };
    let detail = if ignore { "ignored" } else { "restored" };
    finalize_patch(next, action, &key, detail.to_string(), changed)
}

fn apply_learning_add(
    spec: &ArchSpec,
    block: &str,
    rule: &str,
    doc_path: Option<&str>,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let bid = block.trim();
    if !spec.blocks.iter().any(|b| b.id == bid) {
        return Err(AnalyzerError::new(format!("Okänd byggkloss '{bid}'.")));
    }
    if rule.trim().is_empty() {
        return Err(AnalyzerError::new("Regeltext för lärdom får inte vara tom."));
    }
    let rel = match doc_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            if !raw.to_ascii_lowercase().ends_with(".md") {
                return Err(AnalyzerError::new(format!("Lärdomsdokument måste sluta på .md: '{raw}'.")));
            }
            require_safe_norm_path(raw, "dokument-sökväg")?
        }
        None => super::analyzer_doc_health::default_learning_doc_path(bid),
    };

    let mut next = spec.clone();
    if let Some(existing) = next.docs.iter_mut().find(|d| normalize_rel_path(&d.path) == rel) {
        if !existing.blocks.iter().any(|b| b.trim() == bid) {
            existing.blocks.push(bid.to_string());
        }
        if !existing.tags.iter().any(|t| t.trim().eq_ignore_ascii_case("learning")) {
            existing.tags.push("learning".to_string());
        }
    } else {
        let base_id = format!("learning_{bid}");
        let mut doc_id = base_id.clone();
        let mut suffix = 2usize;
        while next.docs.iter().any(|d| d.id == doc_id) {
            doc_id = format!("{base_id}_{suffix}");
            suffix += 1;
        }
        next.docs.push(DocSpec {
            id: doc_id,
            path: rel.clone(),
            title: format!("Lärdomar: {bid}"),
            summary: format!("Kloss-lärdomar och minnesregler för {bid}"),
            blocks: vec![bid.to_string()],
            tags: vec!["learning".to_string()],
        });
    }
    finalize_patch(next, "learning_add", bid, rel, true)
}

pub fn apply_proposal(
    spec: &ArchSpec,
    proposal: &ProposalSpec,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    proposal.validate().map_err(|e| AnalyzerError::new(e.to_string()))?;
    match &proposal.payload {
        ProposalPayload::BlockAdd { block } => apply_block_add(
            spec,
            &BlockAddInput {
                id: block.id.clone(),
                zone: block.zone.clone(),
                status: Some(block.status),
                summary: block.summary.clone(),
                paths: block.paths.clone(),
                tags: block.tags.clone(),
                facade: block.facade.clone(),
                symbols: block.symbols.clone(),
            },
        ),
        ProposalPayload::DriftMap { path, block } => apply_drift_approve_file(spec, path, block),
        ProposalPayload::MatrixSet {
            matrix, name, cell, row, col, expect, owner, test,
        } => apply_matrix_set(
            spec,
            &MatrixSetInput {
                matrix: matrix.clone(),
                name: name.clone(),
                cell: cell.clone(),
                row: row.clone(),
                col: col.clone(),
                expect: expect.clone(),
                owner: owner.clone(),
                test: test.clone(),
            },
        ),
        ProposalPayload::AllowDuplicate { symbol } => apply_allow_duplicate(spec, symbol),
        ProposalPayload::LearningAdd { block, rule, doc_path } => {
            apply_learning_add(spec, block, rule, doc_path.as_deref())
        }
    }
}

fn require_safe_norm_path(raw: &str, label: &str) -> Result<String, AnalyzerError> {
    if !is_safe_rel_path(raw) {
        return Err(AnalyzerError::new(format!("Ogiltig {label} '{raw}'.")));
    }
    Ok(normalize_rel_path(raw))
}

fn clean_list(items: &[String]) -> Vec<String> {
    items
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn finalize_patch(
    next: ArchSpec,
    action: &str,
    target: &str,
    detail: String,
    changed: bool,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    next.validate().map_err(|e| AnalyzerError::new(e.to_string()))?;
    Ok((
        next.normalized(),
        PatchResult {
            action: action.to_string(),
            target: target.to_string(),
            detail,
            changed,
        },
    ))
}

fn find_matching_block_id(spec: &ArchSpec, norm_path: &str) -> Result<Option<String>, AnalyzerError> {
    for block in &spec.blocks {
        for pat in &block.paths {
            let norm_pat = normalize_rel_path(pat);
            let matcher = GlobBuilder::new(&norm_pat)
                .literal_separator(true)
                .build()
                .map_err(|e| AnalyzerError::new(format!("Ogiltigt globmönster '{norm_pat}' i kloss '{}': {e}", block.id)))?
                .compile_matcher();
            if matcher.is_match(norm_path) {
                return Ok(Some(block.id.clone()));
            }
        }
    }
    Ok(None)
}

fn split_cell_tokens(cell: &str) -> Result<(&str, &str), AnalyzerError> {
    let mut parts = cell.trim().split(':');
    let (Some(r), Some(c), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(AnalyzerError::new(format!(
            "Ogiltig cellnyckel '{cell}' (använd '<rad>:<kolumn>', t.ex. '0:0' eller 'new:0')."
        )));
    };
    if r.is_empty() || c.is_empty() {
        return Err(AnalyzerError::new(format!("Ogiltig cellnyckel '{cell}'.")));
    }
    Ok((r, c))
}

fn resolve_axis_index(
    token: &str,
    axis: &mut Vec<String>,
    label_opt: Option<&str>,
    axis_name: &str,
) -> Result<usize, AnalyzerError> {
    let tok = token.trim();
    let flag = if axis_name == "rad" { "row" } else { "col" };
    let clean_label = label_opt.map(str::trim).filter(|s| !s.is_empty());
    if tok.eq_ignore_ascii_case("new") || tok.eq_ignore_ascii_case("append") {
        let label = clean_label.ok_or_else(|| {
            AnalyzerError::new(format!("Ny {axis_name} ('{tok}') kräver namn via --{flag}."))
        })?;
        axis.push(label.to_string());
        return Ok(axis.len() - 1);
    }
    let idx = tok.parse::<usize>().map_err(|_| {
        AnalyzerError::new(format!("Ogiltigt {axis_name}index '{tok}' (ange siffra eller 'new')."))
    })?;
    if idx < axis.len() {
        if let Some(label) = clean_label {
            axis[idx] = label.to_string();
        }
        return Ok(idx);
    }
    if idx == axis.len() {
        let label = clean_label.ok_or_else(|| {
            AnalyzerError::new(format!("Index {idx} skapar en ny {axis_name} och kräver namn via --{flag}."))
        })?;
        axis.push(label.to_string());
        return Ok(idx);
    }
    Err(AnalyzerError::new(format!(
        "{axis_name}index {idx} ligger utanför nuvarande längd ({}).",
        axis.len()
    )))
}

fn status_name(status: BlockStatus) -> &'static str {
    match status {
        BlockStatus::Planned => "planned",
        BlockStatus::Active => "active",
        BlockStatus::Deprecated => "deprecated",
    }
}
