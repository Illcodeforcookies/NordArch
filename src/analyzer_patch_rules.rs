use super::analyzer_types::AnalyzerError;
use crate::schema::{
    is_safe_rel_path, is_valid_id, normalize_rel_path, ArchSpec, DocSpec, MatrixCell, MatrixSpec,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

pub fn apply_matrix_set(
    spec: &ArchSpec,
    input: &MatrixSetInput,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let matrix_id = input.matrix.trim();
    if !is_valid_id(matrix_id) {
        return Err(AnalyzerError::new(format!(
            "Ogiltigt matris-id '{}'.",
            input.matrix
        )));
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
            let m_name = input
                .name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(matrix_id);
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
    matrix.cells.insert(
        cell_key.clone(),
        MatrixCell {
            expect: expect.to_string(),
            owner: owner.to_string(),
            test,
        },
    );

    let changed = next.normalized() != spec.normalized();
    finalize_patch(
        next,
        "matrix_set",
        &format!("{matrix_id}[{cell_key}]"),
        format!("owner={owner}"),
        changed,
    )
}

pub fn apply_allow_duplicate(
    spec: &ArchSpec,
    symbol: &str,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let sym = symbol.trim();
    if sym.is_empty() || sym.contains(char::is_whitespace) {
        return Err(AnalyzerError::new(
            "allow_duplicate kräver ett icke-tomt symbolnamn utan mellanslag.",
        ));
    }
    let mut next = spec.clone();
    let already = next
        .rules
        .allow_duplicate_symbols
        .iter()
        .any(|s| s.trim() == sym);
    if !already {
        next.rules.allow_duplicate_symbols.push(sym.to_string());
    }
    let detail = if already { "already_allowed" } else { "allowed" };
    finalize_patch(next, "allow_duplicate", sym, detail.to_string(), !already)
}

fn apply_key_list_toggle<F>(
    spec: &ArchSpec,
    key: String,
    allow: bool,
    on_labels: (&str, &str),
    off_labels: (&str, &str),
    select_list: F,
) -> Result<(ArchSpec, PatchResult), AnalyzerError>
where
    F: Fn(&mut ArchSpec) -> &mut Vec<String>,
{
    let mut next = spec.normalized();
    let before = select_list(&mut next).clone();
    if allow {
        let list = select_list(&mut next);
        if !list.contains(&key) {
            list.push(key.clone());
        }
    } else {
        select_list(&mut next).retain(|e| e != &key);
    }
    let changed = select_list(&mut next.normalized()) != &before;
    let (action, detail) = if allow { on_labels } else { off_labels };
    finalize_patch(next, action, &key, detail.to_string(), changed)
}

pub fn apply_allow_unused_toggle(
    spec: &ArchSpec,
    raw_key: &str,
    allow: bool,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let key = crate::schema::normalize_allow_unused_key(raw_key).ok_or_else(|| {
        AnalyzerError::new(format!(
            "Ogiltig nyckel '{raw_key}': ange en säker relativ filsökväg, 'kloss::symbol' eller ett symbolnamn utan mellanslag."
        ))
    })?;
    apply_key_list_toggle(
        spec,
        key,
        allow,
        ("cleanup_allow", "allowed"),
        ("cleanup_restore", "restored"),
        |s| &mut s.rules.allow_unused,
    )
}

pub fn apply_allow_duplicate_pair_toggle(
    spec: &ArchSpec,
    raw_key: &str,
    allow: bool,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let key = crate::schema::normalize_allow_duplicate_pair_key(raw_key).ok_or_else(|| {
        AnalyzerError::new(format!(
            "Ogiltig nyckel '{raw_key}': ange '<scope>::<fn>' eller '<scopeA>::<fnA> <-> <scopeB>::<fnB>'."
        ))
    })?;
    apply_key_list_toggle(
        spec,
        key,
        allow,
        ("dupes_allow", "allowed"),
        ("dupes_restore", "restored"),
        |s| &mut s.rules.allow_duplicate_pairs,
    )
}

pub fn apply_exclude_path_toggle(
    spec: &ArchSpec,
    raw_pattern: &str,
    exclude: bool,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    let norm = require_safe_norm_path(raw_pattern, "undantagssökväg")?;
    if norm == "." || norm == "**" {
        return Err(AnalyzerError::new(
            "meta.exclude_paths får inte undanta hela projektroten ('.' eller '**').",
        ));
    }
    let _ = super::ExcludeMatcher::from_patterns(std::slice::from_ref(&norm))?;
    apply_key_list_toggle(
        spec,
        norm,
        exclude,
        ("exclude_add", "excluded"),
        ("exclude_remove", "removed"),
        |s| &mut s.meta.exclude_paths,
    )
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
    apply_key_list_toggle(
        spec,
        key,
        ignore,
        ("cycle_ignore", "ignored"),
        ("cycle_restore", "restored"),
        |s| &mut s.rules.ignored_cycles,
    )
}

pub(super) fn apply_learning_add(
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
        return Err(AnalyzerError::new(
            "Regeltext för lärdom får inte vara tom.",
        ));
    }
    let rel = match doc_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            if !raw.to_ascii_lowercase().ends_with(".md") {
                return Err(AnalyzerError::new(format!(
                    "Lärdomsdokument måste sluta på .md: '{raw}'."
                )));
            }
            require_safe_norm_path(raw, "dokument-sökväg")?
        }
        None => super::analyzer_doc_health::default_learning_doc_path(bid),
    };

    let mut next = spec.clone();
    if let Some(existing) = next
        .docs
        .iter_mut()
        .find(|d| normalize_rel_path(&d.path) == rel)
    {
        if !existing.blocks.iter().any(|b| b.trim() == bid) {
            existing.blocks.push(bid.to_string());
        }
        if !existing
            .tags
            .iter()
            .any(|t| t.trim().eq_ignore_ascii_case("learning"))
        {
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

pub(super) fn require_safe_norm_path(raw: &str, label: &str) -> Result<String, AnalyzerError> {
    if !is_safe_rel_path(raw) {
        return Err(AnalyzerError::new(format!("Ogiltig {label} '{raw}'.")));
    }
    Ok(normalize_rel_path(raw))
}

pub(super) fn finalize_patch(
    next: ArchSpec,
    action: &str,
    target: &str,
    detail: String,
    changed: bool,
) -> Result<(ArchSpec, PatchResult), AnalyzerError> {
    next.validate()
        .map_err(|e| AnalyzerError::new(e.to_string()))?;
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
            AnalyzerError::new(format!(
                "Ny {axis_name} ('{tok}') kräver namn via --{flag}."
            ))
        })?;
        axis.push(label.to_string());
        return Ok(axis.len() - 1);
    }
    let idx = tok.parse::<usize>().map_err(|_| {
        AnalyzerError::new(format!(
            "Ogiltigt {axis_name}index '{tok}' (ange siffra eller 'new')."
        ))
    })?;
    if idx < axis.len() {
        if let Some(label) = clean_label {
            axis[idx] = label.to_string();
        }
        return Ok(idx);
    }
    if idx == axis.len() {
        let label = clean_label.ok_or_else(|| {
            AnalyzerError::new(format!(
                "Index {idx} skapar en ny {axis_name} och kräver namn via --{flag}."
            ))
        })?;
        axis.push(label.to_string());
        return Ok(idx);
    }
    Err(AnalyzerError::new(format!(
        "{axis_name}index {idx} ligger utanför nuvarande längd ({}).",
        axis.len()
    )))
}
