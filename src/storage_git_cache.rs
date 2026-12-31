use super::storage_git::{
    load_git_arch_spec, resolve_commit_sha, resolve_repo_paths_and_verify,
    scan_git_tree_for_spec_with_canonical, validate_git_ref,
};
use super::storage_write::{write_bytes_atomic, StorageError};
use crate::schema::{
    canonical_rules_hash, fnv1a_64_hex, strip_utf8_bom, ArchSpec, CanonicalBlockSpec,
    ObservedSnapshot, OBSERVED_SCANNER_VERSION,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAX_GIT_CACHE_FILES: usize = 10;

pub fn load_git_baseline_cached(
    project_root: &Path,
    arch_path: &Path,
    base_ref: &str,
    cache_dir: Option<&Path>,
) -> Result<(String, ArchSpec, ObservedSnapshot), StorageError> {
    load_git_baseline_impl(
        project_root,
        arch_path,
        base_ref,
        &[],
        cache_dir,
        cache_dir.is_some(),
    )
}

pub fn load_git_baseline_cached_with_canonical(
    project_root: &Path,
    arch_path: &Path,
    base_ref: &str,
    extra_canonical: &[CanonicalBlockSpec],
    cache_dir: Option<&Path>,
) -> Result<(String, ArchSpec, ObservedSnapshot), StorageError> {
    load_git_baseline_impl(
        project_root,
        arch_path,
        base_ref,
        extra_canonical,
        cache_dir,
        cache_dir.is_some(),
    )
}

pub(super) fn load_git_baseline_read_only_cached(
    project_root: &Path,
    arch_path: &Path,
    base_ref: &str,
) -> Result<(String, ArchSpec, ObservedSnapshot), StorageError> {
    let cache_dir = project_root.join(".nordarch").join("git_cache");
    let read_dir = cache_dir.is_dir().then_some(cache_dir.as_path());
    load_git_baseline_impl(project_root, arch_path, base_ref, &[], read_dir, false)
}

fn merge_effective_canonical(
    base: &[CanonicalBlockSpec],
    extra: &[CanonicalBlockSpec],
) -> Vec<CanonicalBlockSpec> {
    if extra.is_empty() {
        return base.to_vec();
    }
    let mut by_id: BTreeMap<String, CanonicalBlockSpec> = BTreeMap::new();
    for cb in base {
        by_id.insert(cb.id.clone(), cb.clone());
    }
    // Arbetskopians regeldefinition ersätter baslinjens för samma id så skärpta
    // eller ändrade mönster får exakt dag-1-spärrhjul utan falsklarm på gammal skuld.
    for cb in extra {
        by_id.insert(cb.id.clone(), cb.clone());
    }
    by_id.into_values().collect()
}

fn load_git_baseline_impl(
    project_root: &Path,
    arch_path: &Path,
    base_ref: &str,
    extra_canonical: &[CanonicalBlockSpec],
    cache_dir: Option<&Path>,
    write_cache: bool,
) -> Result<(String, ArchSpec, ObservedSnapshot), StorageError> {
    let valid_ref = validate_git_ref(base_ref)?;
    let sha = resolve_commit_sha(project_root, &valid_ref)?;
    let (repo_prefix, arch_git_path) =
        resolve_repo_paths_and_verify(project_root, arch_path, &sha)?;
    let spec = load_git_arch_spec(project_root, &sha, &repo_prefix, &arch_git_path)?;
    let effective_canonical = merge_effective_canonical(&spec.canonical_blocks, extra_canonical);
    let eff_hash = canonical_rules_hash(&effective_canonical);

    let Some(dir) = cache_dir else {
        let snap = scan_git_tree_for_spec_with_canonical(
            project_root,
            &sha,
            &repo_prefix,
            &spec,
            &effective_canonical,
        )?;
        return Ok((valid_ref, spec, snap));
    };

    let mut hash_input = spec
        .to_canonical_json_unchecked()
        .map_err(|e| StorageError::new(e.to_string()))?;
    if !eff_hash.is_empty() {
        hash_input.push_str(&eff_hash);
    }
    let arch_hash = fnv1a_64_hex(hash_input.as_bytes());
    let file_name = format!("{sha}_{arch_hash}.json");
    let cache_file = dir.join(&file_name);

    if let Some(cached_snap) = read_cached_snapshot(&cache_file, &spec.meta.project, &eff_hash) {
        return Ok((valid_ref, spec, cached_snap));
    }

    let snap = scan_git_tree_for_spec_with_canonical(
        project_root,
        &sha,
        &repo_prefix,
        &spec,
        &effective_canonical,
    )?;
    if write_cache {
        if let Ok(mut json) = serde_json::to_string(&snap) {
            json.push('\n');
            if write_bytes_atomic(&cache_file, json.as_bytes()).is_ok() {
                prune_git_cache_dir(dir, &file_name);
            }
        }
    }

    Ok((valid_ref, spec, snap))
}

fn read_cached_snapshot(
    path: &Path,
    project: &str,
    expected_canonical_hash: &str,
) -> Option<ObservedSnapshot> {
    if !path.is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(path).ok()?;
    let clean = strip_utf8_bom(&raw);
    let snap: ObservedSnapshot = serde_json::from_str(clean).ok()?;
    if snap.schema_version != 1
        || snap.scanner_version != OBSERVED_SCANNER_VERSION
        || snap.project != project
        || snap.canonical_rules_hash != expected_canonical_hash
    {
        return None;
    }
    Some(snap)
}

fn is_git_cache_filename(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".json") else {
        return false;
    };
    let Some((sha, hash)) = stem.split_once('_') else {
        return false;
    };
    sha.len() == 40
        && sha.bytes().all(|b| b.is_ascii_hexdigit())
        && hash.len() == 16
        && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn prune_git_cache_dir(cache_dir: &Path, keep_name: &str) {
    let Ok(rd) = std::fs::read_dir(cache_dir) else {
        return;
    };
    let mut entries: Vec<(u128, String, PathBuf)> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_git_cache_filename(name) {
            continue;
        }
        let mtime_ns = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        entries.push((mtime_ns, name.to_string(), path));
    }

    if entries.len() <= MAX_GIT_CACHE_FILES {
        return;
    }
    entries.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));

    let mut to_remove = entries.len() - MAX_GIT_CACHE_FILES;
    for (_, name, path) in entries {
        if to_remove == 0 {
            break;
        }
        if name == keep_name {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            to_remove -= 1;
        }
    }
}
