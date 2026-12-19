use super::storage_includes::load_arch_with_include_paths;
use super::storage_scan::{detect_enabled_language, is_ignored_dir, is_pure_test_path, EnabledLangs};
use super::{is_excluded_dir_entry, join_rel_os_path, StorageError};
use crate::analyzer::ExcludeMatcher;
use crate::schema::{normalize_rel_path, ArchSpec};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceFingerprint {
    pub fingerprint: String,
    pub file_count: usize,
}

pub fn compute_workspace_fingerprint(
    project_root: &Path,
    arch_path: &Path,
    layout_path: Option<&Path>,
    proposals_dir: Option<&Path>,
) -> Result<WorkspaceFingerprint, StorageError> {
    let (spec, inc_paths) = load_arch_with_include_paths(project_root, arch_path)?;
    compute_workspace_fingerprint_for_spec(
        project_root,
        &spec,
        Some(arch_path),
        &inc_paths,
        layout_path,
        proposals_dir,
    )
}

pub fn compute_workspace_fingerprint_for_spec(
    project_root: &Path,
    spec: &ArchSpec,
    arch_path: Option<&Path>,
    inc_paths: &[PathBuf],
    layout_path: Option<&Path>,
    proposals_dir: Option<&Path>,
) -> Result<WorkspaceFingerprint, StorageError> {
    let exclude = ExcludeMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;
    let lang_flags = EnabledLangs::from_spec(&spec.meta.languages);
    let mut entries: BTreeSet<(String, u64, u128)> = BTreeSet::new();

    if let Some(ap) = arch_path {
        record_file_meta("arch", ap, &mut entries);
    }
    for (idx, inc_path) in inc_paths.iter().enumerate() {
        record_file_meta(&format!("inc:{idx}"), inc_path, &mut entries);
    }
    if let Some(lp) = layout_path {
        record_file_meta("layout", lp, &mut entries);
    }
    if let Some(pdir) = proposals_dir {
        if pdir.is_dir() {
            if let Ok(read_dir) = std::fs::read_dir(pdir) {
                for ent in read_dir.flatten() {
                    let p = ent.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("json") {
                        let name = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("proposal");
                        record_file_meta(&format!("prop:{name}"), &p, &mut entries);
                    }
                }
            }
        }
    }
    for d in &spec.docs {
        let norm = normalize_rel_path(&d.path);
        let dp = join_rel_os_path(project_root, &norm);
        record_file_meta(&format!("doc:{norm}"), &dp, &mut entries);
    }

    let mut source_count = 0usize;
    for raw_root in &spec.meta.roots {
        let norm_root = normalize_rel_path(raw_root);
        if norm_root != "." && exclude.is_excluded_dir(&norm_root) {
            continue;
        }
        let start = join_rel_os_path(project_root, &norm_root);
        if !start.exists() {
            continue;
        }
        for entry in WalkDir::new(&start)
            .into_iter()
            .filter_entry(|e| !is_ignored_dir(e) && !is_excluded_dir_entry(project_root, e, &exclude))
        {
            let Ok(entry) = entry else {
                continue;
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(rel) = entry.path().strip_prefix(project_root) else {
                continue;
            };
            let rel_norm = normalize_rel_path(&rel.to_string_lossy());
            if is_pure_test_path(&rel_norm) || exclude.is_excluded(&rel_norm) {
                continue;
            }
            let is_csproj = rel_norm.to_ascii_lowercase().ends_with(".csproj");
            if !is_csproj && detect_enabled_language(&rel_norm, &lang_flags).is_none() {
                continue;
            }
            source_count += 1;
            if let Ok(meta) = entry.metadata() {
                let size = meta.len();
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                entries.insert((format!("src:{rel_norm}"), size, mtime));
            }
        }
    }

    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (key, size, mtime) in &entries {
        hash = fnv1a_bytes(hash, key.as_bytes());
        hash = fnv1a_bytes(hash, &[0]);
        hash = fnv1a_bytes(hash, &size.to_le_bytes());
        hash = fnv1a_bytes(hash, &mtime.to_le_bytes());
    }

    Ok(WorkspaceFingerprint {
        fingerprint: format!("{hash:016x}"),
        file_count: source_count,
    })
}

fn record_file_meta(key: &str, path: &Path, entries: &mut BTreeSet<(String, u64, u128)>) {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.is_file() {
            let size = meta.len();
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            entries.insert((key.to_string(), size, mtime));
        }
    }
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
