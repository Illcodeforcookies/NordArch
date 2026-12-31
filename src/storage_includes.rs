use super::storage_docs::write_arch_atomic;
use super::storage_scan::join_rel_os_path;
use super::storage_write::{write_bytes_atomic, FileLock, StorageError};
use crate::schema::{
    is_safe_rel_path, merge_arch_includes, normalize_rel_path, ArchIncludeSpec, ArchSpec,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MAX_INCLUDE_DEPTH: usize = 16;

struct LoadedFragment {
    path: PathBuf,
    spec: ArchIncludeSpec,
}

pub fn infer_project_root(arch_path: &Path) -> PathBuf {
    let Some(parent) = arch_path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return PathBuf::from(".");
    };
    if parent.file_name().and_then(|n| n.to_str()) == Some("docs") {
        if let Some(grand) = parent.parent().filter(|p| !p.as_os_str().is_empty()) {
            return grand.to_path_buf();
        }
        return PathBuf::from(".");
    }
    parent.to_path_buf()
}

pub fn load_arch_spec_in_root(
    project_root: &Path,
    arch_path: &Path,
) -> Result<ArchSpec, StorageError> {
    Ok(load_arch_with_include_paths(project_root, arch_path)?.0)
}

pub(super) fn load_arch_with_include_paths(
    project_root: &Path,
    arch_path: &Path,
) -> Result<(ArchSpec, Vec<PathBuf>), StorageError> {
    let raw = std::fs::read_to_string(arch_path).map_err(|e| {
        StorageError::new(format!("Kunde inte läsa arch.json ({}): {e}", arch_path.display()))
    })?;
    let root_spec = ArchSpec::from_json_str_raw(&raw).map_err(|e| StorageError::new(e.to_string()))?;
    if root_spec.includes.is_empty() {
        root_spec
            .validate()
            .map_err(|e| StorageError::new(e.to_string()))?;
        return Ok((root_spec, Vec::new()));
    }

    let frags = load_fragments_recursive(project_root, arch_path, &root_spec.includes)?;
    let inc_paths: Vec<PathBuf> = frags.iter().map(|f| f.path.clone()).collect();
    let frag_specs: Vec<ArchIncludeSpec> = frags.into_iter().map(|f| f.spec).collect();
    let merged =
        merge_arch_includes(root_spec, &frag_specs).map_err(|e| StorageError::new(e.to_string()))?;
    Ok((merged, inc_paths))
}

pub fn mutate_arch_atomic<F, T>(arch_path: &Path, mutator: F) -> Result<T, StorageError>
where
    F: FnOnce(&ArchSpec) -> Result<(ArchSpec, T), String>,
{
    mutate_arch_atomic_in_root(&infer_project_root(arch_path), arch_path, mutator)
}

pub fn mutate_arch_atomic_in_root<F, T>(
    project_root: &Path,
    arch_path: &Path,
    mutator: F,
) -> Result<T, StorageError>
where
    F: FnOnce(&ArchSpec) -> Result<(ArchSpec, T), String>,
{
    if !arch_path.is_file() {
        return Err(StorageError::new(format!(
            "Kunde inte läsa arch.json ({}): filen finns inte.",
            arch_path.display()
        )));
    }
    let _root_lock = FileLock::acquire(arch_path)?;
    let raw = std::fs::read_to_string(arch_path).map_err(|e| {
        StorageError::new(format!("Kunde inte läsa arch.json ({}): {e}", arch_path.display()))
    })?;
    let raw_root = ArchSpec::from_json_str_raw(&raw).map_err(|e| StorageError::new(e.to_string()))?;

    if raw_root.includes.is_empty() {
        raw_root
            .validate()
            .map_err(|e| StorageError::new(e.to_string()))?;
        let (next_spec, outcome) = mutator(&raw_root).map_err(StorageError::new)?;
        write_arch_atomic(arch_path, &next_spec)?;
        return Ok(outcome);
    }

    let orig_frags = load_fragments_recursive(project_root, arch_path, &raw_root.includes)?;
    let frag_specs: Vec<ArchIncludeSpec> = orig_frags.iter().map(|f| f.spec.clone()).collect();
    let merged_before = merge_arch_includes(raw_root.clone(), &frag_specs)
        .map_err(|e| StorageError::new(e.to_string()))?;
    let (merged_after, outcome) = mutator(&merged_before).map_err(StorageError::new)?;
    merged_after
        .validate()
        .map_err(|e| StorageError::new(e.to_string()))?;
    let merged_after = merged_after.normalized();

    let owners = build_ownership_maps(&orig_frags);

    let mut next_root = raw_root.clone();
    next_root.meta = merged_after.meta.clone();
    next_root.meta.exclude_paths.clear();
    next_root.rules.max_file_lines = merged_after.rules.max_file_lines;
    next_root.rules.allow_cycles = merged_after.rules.allow_cycles;
    next_root.rules.unmapped_file_mode = merged_after.rules.unmapped_file_mode;
    next_root.rules.forbid_tag_deps.clear();
    next_root.rules.rejected_paths.clear();
    next_root.rules.allow_duplicate_symbols.clear();
    next_root.rules.allow_duplicate_pairs.clear();
    next_root.rules.allow_unused.clear();
    next_root.rules.ignored_cycles.clear();
    next_root.rules.sql_allowed_tags.clear();
    next_root.zones.clear();
    next_root.blocks.clear();
    next_root.flows.clear();
    next_root.matrices.clear();
    next_root.docs.clear();
    next_root.canonical_blocks.clear();

    let mut next_frags: Vec<ArchIncludeSpec> = orig_frags
        .iter()
        .map(|f| {
            let mut empty = f.spec.clone();
            empty.exclude_paths.clear();
            empty.forbid_tag_deps.clear();
            empty.rejected_paths.clear();
            empty.allow_duplicate_symbols.clear();
            empty.allow_duplicate_pairs.clear();
            empty.allow_unused.clear();
            empty.ignored_cycles.clear();
            empty.sql_allowed_tags.clear();
            empty.zones.clear();
            empty.blocks.clear();
            empty.flows.clear();
            empty.matrices.clear();
            empty.docs.clear();
            empty.canonical_blocks.clear();
            empty
        })
        .collect();

    for b in merged_after.blocks {
        if let Some(&idx) = owners.blocks.get(&b.id) {
            next_frags[idx].blocks.push(b);
        } else {
            next_root.blocks.push(b);
        }
    }
    for m in merged_after.matrices {
        if let Some(&idx) = owners.matrices.get(&m.id) {
            next_frags[idx].matrices.push(m);
        } else {
            next_root.matrices.push(m);
        }
    }
    for z in merged_after.zones {
        if let Some(&idx) = owners.zones.get(&z.id) {
            next_frags[idx].zones.push(z);
        } else {
            next_root.zones.push(z);
        }
    }
    for fl in merged_after.flows {
        if let Some(&idx) = owners.flows.get(&fl.id) {
            next_frags[idx].flows.push(fl);
        } else {
            next_root.flows.push(fl);
        }
    }
    for d in merged_after.docs {
        if let Some(&idx) = owners.docs.get(&d.id) {
            next_frags[idx].docs.push(d);
        } else {
            next_root.docs.push(d);
        }
    }
    for cb in merged_after.canonical_blocks {
        if let Some(&idx) = owners.canonical_blocks.get(&cb.id) {
            next_frags[idx].canonical_blocks.push(cb);
        } else {
            next_root.canonical_blocks.push(cb);
        }
    }
    for p in merged_after.meta.exclude_paths {
        let norm = normalize_rel_path(&p);
        if let Some(&idx) = owners.exclude_paths.get(&norm) {
            next_frags[idx].exclude_paths.push(norm);
        } else {
            next_root.meta.exclude_paths.push(norm);
        }
    }
    for r in merged_after.rules.forbid_tag_deps {
        if let Some(&idx) = owners.tags.get(&r) {
            next_frags[idx].forbid_tag_deps.push(r);
        } else {
            next_root.rules.forbid_tag_deps.push(r);
        }
    }
    for p in merged_after.rules.rejected_paths {
        let norm = normalize_rel_path(&p);
        if let Some(&idx) = owners.rejected.get(&norm) {
            next_frags[idx].rejected_paths.push(norm);
        } else {
            next_root.rules.rejected_paths.push(norm);
        }
    }
    for sym in merged_after.rules.allow_duplicate_symbols {
        let trimmed = sym.trim().to_string();
        if let Some(&idx) = owners.duplicates.get(&trimmed) {
            next_frags[idx].allow_duplicate_symbols.push(trimmed);
        } else {
            next_root.rules.allow_duplicate_symbols.push(trimmed);
        }
    }
    for pair in merged_after.rules.allow_duplicate_pairs {
        let key = crate::schema::normalize_allow_duplicate_pair_key(&pair)
            .unwrap_or_else(|| pair.trim().to_string());
        if let Some(&idx) = owners.duplicate_pairs.get(&key) {
            next_frags[idx].allow_duplicate_pairs.push(key);
        } else {
            next_root.rules.allow_duplicate_pairs.push(key);
        }
    }
    for entry in merged_after.rules.allow_unused {
        let key = crate::schema::normalize_allow_unused_key(&entry)
            .unwrap_or_else(|| entry.trim().to_string());
        if let Some(&idx) = owners.allow_unused.get(&key) {
            next_frags[idx].allow_unused.push(key);
        } else {
            next_root.rules.allow_unused.push(key);
        }
    }
    for cyc in merged_after.rules.ignored_cycles {
        let key = crate::schema::normalize_cycle_key(&cyc).unwrap_or_else(|| cyc.trim().to_string());
        if let Some(&idx) = owners.cycles.get(&key) {
            next_frags[idx].ignored_cycles.push(key);
        } else {
            next_root.rules.ignored_cycles.push(key);
        }
    }
    for tag in merged_after.rules.sql_allowed_tags {
        let trimmed = tag.trim().to_string();
        if let Some(&idx) = owners.sql_tags.get(&trimmed) {
            next_frags[idx].sql_allowed_tags.push(trimmed);
        } else {
            next_root.rules.sql_allowed_tags.push(trimmed);
        }
    }

    // Validera sammanslagningen innan något skrivs till disk.
    merge_arch_includes(next_root.clone(), &next_frags)
        .map_err(|e| StorageError::new(e.to_string()))?;

    for (idx, next_frag) in next_frags.iter().enumerate() {
        if next_frag.normalized() != orig_frags[idx].spec.normalized() {
            let frag_path = &orig_frags[idx].path;
            let _frag_lock = FileLock::acquire(frag_path)?;
            let json = next_frag
                .to_canonical_json()
                .map_err(|e| StorageError::new(e.to_string()))?;
            write_bytes_atomic(frag_path, json.as_bytes())?;
        }
    }

    if next_root.normalized() != raw_root.normalized() {
        let json = next_root
            .to_canonical_json_unchecked()
            .map_err(|e| StorageError::new(e.to_string()))?;
        write_bytes_atomic(arch_path, json.as_bytes())?;
    }

    Ok(outcome)
}

#[derive(Default)]
struct IncludeOwnershipMaps {
    blocks: BTreeMap<String, usize>,
    matrices: BTreeMap<String, usize>,
    zones: BTreeMap<String, usize>,
    flows: BTreeMap<String, usize>,
    docs: BTreeMap<String, usize>,
    canonical_blocks: BTreeMap<String, usize>,
    exclude_paths: BTreeMap<String, usize>,
    tags: BTreeMap<crate::schema::ForbidTagRule, usize>,
    rejected: BTreeMap<String, usize>,
    duplicates: BTreeMap<String, usize>,
    duplicate_pairs: BTreeMap<String, usize>,
    allow_unused: BTreeMap<String, usize>,
    cycles: BTreeMap<String, usize>,
    sql_tags: BTreeMap<String, usize>,
}

fn build_ownership_maps(frags: &[LoadedFragment]) -> IncludeOwnershipMaps {
    let mut owners = IncludeOwnershipMaps::default();
    for (idx, frag) in frags.iter().enumerate() {
        let norm = frag.spec.normalized();
        for b in norm.blocks {
            owners.blocks.entry(b.id).or_insert(idx);
        }
        for m in norm.matrices {
            owners.matrices.entry(m.id).or_insert(idx);
        }
        for z in norm.zones {
            owners.zones.entry(z.id).or_insert(idx);
        }
        for f in norm.flows {
            owners.flows.entry(f.id).or_insert(idx);
        }
        for d in norm.docs {
            owners.docs.entry(d.id).or_insert(idx);
        }
        for cb in norm.canonical_blocks {
            owners.canonical_blocks.entry(cb.id).or_insert(idx);
        }
        for p in norm.exclude_paths {
            owners.exclude_paths.entry(p).or_insert(idx);
        }
        for r in norm.forbid_tag_deps {
            owners.tags.entry(r).or_insert(idx);
        }
        for p in norm.rejected_paths {
            owners.rejected.entry(p).or_insert(idx);
        }
        for s in norm.allow_duplicate_symbols {
            owners.duplicates.entry(s).or_insert(idx);
        }
        for p in norm.allow_duplicate_pairs {
            owners.duplicate_pairs.entry(p).or_insert(idx);
        }
        for u in norm.allow_unused {
            owners.allow_unused.entry(u).or_insert(idx);
        }
        for c in norm.ignored_cycles {
            owners.cycles.entry(c).or_insert(idx);
        }
        for tag in norm.sql_allowed_tags {
            owners.sql_tags.entry(tag).or_insert(idx);
        }
    }
    owners
}

fn load_fragments_recursive(
    project_root: &Path,
    arch_path: &Path,
    includes: &[String],
) -> Result<Vec<LoadedFragment>, StorageError> {
    let arch_dir = arch_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canon_root = canonicalize_or_abs(project_root).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte lösa projektrot {}: {e}",
            project_root.display()
        ))
    })?;
    let canon_arch_dir = canonicalize_or_abs(arch_dir).ok();
    let canon_entry = canonicalize_or_abs(arch_path).unwrap_or_else(|_| arch_path.to_path_buf());

    let mut stack = vec![canon_entry];
    let mut visited = BTreeSet::new();
    let mut out = Vec::new();

    for inc in includes {
        load_one_fragment(
            inc,
            project_root,
            arch_dir,
            &canon_root,
            canon_arch_dir.as_deref(),
            &mut stack,
            &mut visited,
            &mut out,
            1,
        )?;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn load_one_fragment(
    raw_inc: &str,
    project_root: &Path,
    arch_dir: &Path,
    canon_root: &Path,
    canon_arch_dir: Option<&Path>,
    stack: &mut Vec<PathBuf>,
    visited: &mut BTreeSet<PathBuf>,
    out: &mut Vec<LoadedFragment>,
    depth: usize,
) -> Result<(), StorageError> {
    if depth > MAX_INCLUDE_DEPTH {
        return Err(StorageError::new(format!(
            "Include-djup överstiger maxgränsen ({MAX_INCLUDE_DEPTH}) vid '{raw_inc}'."
        )));
    }
    if !is_safe_rel_path(raw_inc) {
        return Err(StorageError::new(format!(
            "Ogiltig include-sökväg '{raw_inc}': måste vara en säker relativ sökväg."
        )));
    }
    let norm = normalize_rel_path(raw_inc);
    let resolved = resolve_include_path(&norm, project_root, arch_dir, canon_root, canon_arch_dir)?;

    if stack.contains(&resolved) {
        let mut chain: Vec<String> = stack
            .iter()
            .map(|p| p.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string())
            .collect();
        chain.push(
            resolved
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?")
                .to_string(),
        );
        return Err(StorageError::new(format!(
            "Cirkulär include i arch.json: {}",
            chain.join(" -> ")
        )));
    }
    if !visited.insert(resolved.clone()) {
        return Ok(());
    }

    let raw = std::fs::read_to_string(&resolved).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte läsa include-fil {} ({norm}): {e}",
            resolved.display()
        ))
    })?;
    let frag = ArchIncludeSpec::from_json_str(&raw)
        .map_err(|e| StorageError::new(format!("{norm}: {e}")))?;

    stack.push(resolved.clone());
    for sub_inc in &frag.includes {
        load_one_fragment(
            sub_inc,
            project_root,
            arch_dir,
            canon_root,
            canon_arch_dir,
            stack,
            visited,
            out,
            depth + 1,
        )?;
    }
    stack.pop();

    out.push(LoadedFragment {
        path: resolved,
        spec: frag,
    });
    Ok(())
}

fn resolve_include_path(
    norm: &str,
    project_root: &Path,
    arch_dir: &Path,
    canon_root: &Path,
    canon_arch_dir: Option<&Path>,
) -> Result<PathBuf, StorageError> {
    let mut candidates = vec![join_rel_os_path(project_root, norm)];
    if arch_dir != project_root {
        candidates.push(join_rel_os_path(arch_dir, norm));
    }
    for cand in candidates {
        if !cand.is_file() {
            continue;
        }
        let canon = canonicalize_or_abs(&cand).map_err(|e| {
            StorageError::new(format!("Kunde inte lösa include-fil '{norm}': {e}"))
        })?;
        let in_root = canon.starts_with(canon_root);
        let in_arch_dir = canon_arch_dir.is_some_and(|d| canon.starts_with(d));
        if !in_root && !in_arch_dir {
            return Err(StorageError::new(format!(
                "Include-fil '{norm}' pekar utanför projektroten."
            )));
        }
        return Ok(canon);
    }
    Err(StorageError::new(format!("Include-fil saknas: '{norm}'.")))
}

pub(super) fn canonicalize_or_abs(path: &Path) -> Result<PathBuf, std::io::Error> {
    match std::fs::canonicalize(path) {
        Ok(p) => Ok(p),
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            if std::fs::symlink_metadata(path)?.file_type().is_symlink() {
                return Err(err);
            }
            std::path::absolute(path)
        }
        Err(err) => Err(err),
    }
}
