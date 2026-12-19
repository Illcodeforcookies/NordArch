use super::storage_scan::{is_excluded_dir_entry, is_ignored_dir, join_rel_os_path};
use super::storage_write::{write_bytes_atomic, FileLock, StorageError};
use crate::analyzer::{default_learning_doc_path, parse_learning_bullets, ExcludeMatcher};
use crate::schema::{is_safe_rel_path, is_valid_id, normalize_rel_path, strip_utf8_bom, ArchSpec};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use walkdir::{DirEntry, WalkDir};

pub fn append_block_learning_md(
    project_root: &Path,
    block_id: &str,
    rule: &str,
    custom_rel_path: Option<&str>,
) -> Result<String, StorageError> {
    let bid = block_id.trim();
    if !is_valid_id(bid) {
        return Err(StorageError::new(format!(
            "Ogiltigt kloss-id '{block_id}' för lärdomsdokument."
        )));
    }
    let clean_rule = rule
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if clean_rule.is_empty() {
        return Err(StorageError::new(
            "Regeltext för kloss-lärdom får inte vara tom.",
        ));
    }

    let raw_rel = match custom_rel_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => custom.to_string(),
        None => default_learning_doc_path(bid),
    };
    if !is_safe_rel_path(&raw_rel) || !raw_rel.to_ascii_lowercase().ends_with(".md") {
        return Err(StorageError::new(format!(
            "Ogiltig relativ Markdown-sökväg för lärdom: '{raw_rel}'."
        )));
    }
    let rel_path = normalize_rel_path(&raw_rel);
    let full_path = join_rel_os_path(project_root, &rel_path);
    ensure_within_project_root(project_root, &full_path)?;
    let _lock = FileLock::acquire(&full_path)?;

    let file_existed = full_path.exists();
    let mut content = if file_existed {
        let raw = std::fs::read_to_string(&full_path).map_err(|e| {
            StorageError::new(format!(
                "Kunde inte läsa lärdomsfil {}: {e}",
                full_path.display()
            ))
        })?;
        strip_utf8_bom(&raw).to_string()
    } else {
        format!("# Lärdomar — {bid}\n\n")
    };

    let existing_bullets = parse_learning_bullets(&content);
    let needle = clean_rule.to_lowercase();
    if file_existed && existing_bullets.iter().any(|b| b.to_lowercase() == needle) {
        return Ok(rel_path);
    }

    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str("- ");
    content.push_str(&clean_rule);
    content.push('\n');

    write_bytes_atomic(&full_path, content.as_bytes())?;
    Ok(rel_path)
}

pub fn load_block_learnings(
    project_root: &Path,
    spec: &ArchSpec,
) -> BTreeMap<String, Vec<String>> {
    let mut paths_by_block: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for doc in &spec.docs {
        let is_learning = doc
            .tags
            .iter()
            .any(|t| t.trim().eq_ignore_ascii_case("learning"));
        if !is_learning || !is_safe_rel_path(&doc.path) {
            continue;
        }
        let norm_path = normalize_rel_path(&doc.path);
        for bid in &doc.blocks {
            let clean_bid = bid.trim();
            if !clean_bid.is_empty() {
                paths_by_block
                    .entry(clean_bid.to_string())
                    .or_default()
                    .insert(norm_path.clone());
            }
        }
    }

    for block in &spec.blocks {
        let default_rel = default_learning_doc_path(&block.id);
        let full = join_rel_os_path(project_root, &default_rel);
        if full.is_file() {
            paths_by_block
                .entry(block.id.clone())
                .or_default()
                .insert(default_rel);
        }
    }

    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (bid, rel_paths) in paths_by_block {
        let mut merged = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for rel in rel_paths {
            let full = join_rel_os_path(project_root, &rel);
            let Ok(raw) = std::fs::read_to_string(&full) else {
                continue;
            };
            for bullet in parse_learning_bullets(strip_utf8_bom(&raw)) {
                let key = bullet.to_lowercase();
                if seen.insert(key) {
                    merged.push(bullet);
                }
            }
        }
        if !merged.is_empty() {
            out.insert(bid, merged);
        }
    }
    out
}

pub fn discover_unindexed_docs(project_root: &Path, spec: &ArchSpec) -> Vec<String> {
    let exclude = ExcludeMatcher::new(spec)
        .unwrap_or_else(|_| ExcludeMatcher::from_valid_patterns(&spec.meta.exclude_paths));
    discover_unindexed_docs_with_exclude(project_root, spec, &exclude)
}

pub(super) fn discover_unindexed_docs_with_exclude(
    project_root: &Path,
    spec: &ArchSpec,
    exclude: &ExcludeMatcher,
) -> Vec<String> {
    let docs_dir = project_root.join("docs");
    if !docs_dir.is_dir() {
        return Vec::new();
    }

    let indexed: BTreeSet<String> = spec
        .docs
        .iter()
        .map(|d| normalize_rel_path(&d.path))
        .collect();

    let mut unindexed: BTreeSet<String> = BTreeSet::new();
    let walker = WalkDir::new(&docs_dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            !is_ignored_dir(e)
                && !is_learnings_dir(project_root, e)
                && !is_excluded_dir_entry(project_root, e, exclude)
        });

    for entry in walker.flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(project_root) else {
            continue;
        };
        let norm_rel = normalize_rel_path(&rel.to_string_lossy());
        if exclude.is_excluded(&norm_rel) || !norm_rel.to_ascii_lowercase().ends_with(".md") {
            continue;
        }
        if norm_rel.starts_with("docs/learnings/") {
            continue;
        }
        if !indexed.contains(&norm_rel) {
            unindexed.insert(norm_rel);
        }
    }

    unindexed.into_iter().collect()
}

fn is_learnings_dir(project_root: &Path, entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    let Ok(rel) = entry.path().strip_prefix(project_root) else {
        return false;
    };
    let norm = normalize_rel_path(&rel.to_string_lossy());
    norm == "docs/learnings" || norm.starts_with("docs/learnings/")
}

fn ensure_within_project_root(project_root: &Path, target: &Path) -> Result<(), StorageError> {
    let canon_root = std::fs::canonicalize(project_root).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte läsa projektrot {}: {e}",
            project_root.display()
        ))
    })?;
    let mut probe = Some(target);
    while let Some(cur) = probe {
        if cur.exists() {
            let canon = std::fs::canonicalize(cur).map_err(|e| {
                StorageError::new(format!("Kunde inte validera sökväg {}: {e}", cur.display()))
            })?;
            if !canon.starts_with(&canon_root) {
                return Err(StorageError::new(format!(
                    "Sökvägen '{}' pekar utanför projektroten via länk.",
                    target.display()
                )));
            }
            return Ok(());
        }
        probe = cur.parent();
    }
    Ok(())
}
