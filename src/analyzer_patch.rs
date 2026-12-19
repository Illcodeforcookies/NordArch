use super::analyzer_patch_rules::{
    apply_allow_duplicate, apply_learning_add, apply_matrix_set, finalize_patch,
    require_safe_norm_path, MatrixSetInput, PatchResult,
};
use super::analyzer_types::AnalyzerError;
use crate::schema::{
    is_valid_id, normalize_rel_path, ArchSpec, BlockSpec, BlockStatus, ProposalPayload,
    ProposalSpec,
};
use globset::GlobBuilder;
use serde::{Deserialize, Serialize};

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

fn clean_list(items: &[String]) -> Vec<String> {
    items
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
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

fn status_name(status: BlockStatus) -> &'static str {
    match status {
        BlockStatus::Planned => "planned",
        BlockStatus::Active => "active",
        BlockStatus::Deprecated => "deprecated",
    }
}
