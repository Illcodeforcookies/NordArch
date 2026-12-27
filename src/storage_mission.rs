use super::storage_git::{
    resolve_repo_prefix, resolve_repo_prefix_and_verify, run_git_bytes, strip_prefix_ci,
    validate_git_ref,
};
use super::storage_write::{write_bytes_atomic, FileLock, StorageError};
use crate::schema::{normalize_rel_path, MissionSpec};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MISSION_REL_PATH: &str = ".nordarch/mission.json";

fn mission_file_path(project_root: &Path) -> PathBuf {
    project_root.join(MISSION_REL_PATH)
}

pub fn load_mission_spec(project_root: &Path) -> Result<Option<MissionSpec>, StorageError> {
    let path = mission_file_path(project_root);
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte läsa uppdragslås ({}): {e}",
            path.display()
        ))
    })?;
    let spec = MissionSpec::from_json_str(&raw)
        .map_err(|e| StorageError::new(format!("{}: {e}", path.display())))?;
    Ok(Some(spec))
}

pub fn write_mission_atomic(
    project_root: &Path,
    spec: &MissionSpec,
) -> Result<PathBuf, StorageError> {
    spec.validate()
        .map_err(|e| StorageError::new(e.to_string()))?;
    if let Some(base_ref) = spec.base_ref.as_deref() {
        validate_git_ref(base_ref)?;
    }
    let path = mission_file_path(project_root);
    let _lock = FileLock::acquire(&path)?;
    let json = spec
        .to_canonical_json()
        .map_err(|e| StorageError::new(e.to_string()))?;
    write_bytes_atomic(&path, json.as_bytes())?;
    Ok(path)
}

pub fn clear_mission_file(project_root: &Path) -> Result<bool, StorageError> {
    let path = mission_file_path(project_root);
    if !path.exists() {
        return Ok(false);
    }
    if !path.is_file() {
        return Err(StorageError::new(format!(
            "Uppdragslås-sökvägen är inte en fil: {}",
            path.display()
        )));
    }
    let _lock = FileLock::acquire(&path)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(StorageError::new(format!(
            "Kunde inte rensa uppdragslås ({}): {err}",
            path.display()
        ))),
    }
}

pub fn collect_git_changed_files(
    project_root: &Path,
    base_ref: Option<&str>,
) -> Result<Vec<String>, StorageError> {
    let (valid_ref, repo_prefix) = match base_ref.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw_ref) => {
            let valid = validate_git_ref(raw_ref)?;
            let (_, prefix) = resolve_repo_prefix_and_verify(project_root, &valid)?;
            (Some(valid), prefix)
        }
        None => {
            let (_, prefix) = resolve_repo_prefix(project_root)?;
            (None, prefix)
        }
    };

    let mut changed: BTreeSet<String> = BTreeSet::new();

    let status_raw = run_git_bytes(project_root, &["status", "--porcelain=v1", "-z", "-uall"])?;
    for git_path in parse_porcelain_z_paths(&status_raw) {
        if let Some(rel) = relativize_git_path(&git_path, &repo_prefix) {
            changed.insert(rel);
        }
    }

    if let Some(git_ref) = valid_ref {
        let diff_raw = run_git_bytes(project_root, &["diff", "--name-only", "-z", &git_ref, "--"])?;
        for entry in diff_raw.split(|&b| b == 0).filter(|s| !s.is_empty()) {
            if let Ok(git_path) = std::str::from_utf8(entry) {
                if let Some(rel) = relativize_git_path(git_path, &repo_prefix) {
                    changed.insert(rel);
                }
            }
        }
    }

    Ok(changed.into_iter().collect())
}

fn parse_porcelain_z_paths(raw: &[u8]) -> Vec<String> {
    let mut parts = raw.split(|&b| b == 0).filter(|s| !s.is_empty());
    let mut out = Vec::new();
    while let Some(rec) = parts.next() {
        if rec.len() < 4 || rec[2] != b' ' {
            continue;
        }
        let x = rec[0];
        let y = rec[1];
        if let Ok(path) = std::str::from_utf8(&rec[3..]) {
            out.push(path.to_string());
        }
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            if let Some(orig) = parts.next() {
                if let Ok(orig_path) = std::str::from_utf8(orig) {
                    out.push(orig_path.to_string());
                }
            }
        }
    }
    out
}

fn relativize_git_path(git_path: &str, repo_prefix: &str) -> Option<String> {
    let norm_git = normalize_rel_path(git_path);
    if norm_git.is_empty() || norm_git == "." {
        return None;
    }
    let rel = if repo_prefix.is_empty() {
        norm_git
    } else {
        let stripped = strip_prefix_ci(&norm_git, repo_prefix)?;
        normalize_rel_path(&stripped)
    };
    if rel.is_empty() || rel == "." {
        return None;
    }
    Some(rel)
}
