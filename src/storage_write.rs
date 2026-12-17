use crate::schema::{is_valid_id, ArchSpec, ProposalSpec};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::{load_arch_spec, write_arch_atomic, write_bytes_atomic, StorageError};

const LOCK_MAX_ATTEMPTS: usize = 50;
const LOCK_RETRY_MS: u64 = 20;
const LOCK_STALE_SECS: u64 = 30;

struct FileLock {
    path: PathBuf,
}

impl FileLock {
    fn acquire(target: &Path) -> Result<Self, StorageError> {
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent).map_err(|e| {
            StorageError::new(format!("Kunde inte skapa mapp {}: {e}", parent.display()))
        })?;

        let lock_path = PathBuf::from(format!("{}.lock", target.display()));
        for attempt in 0..LOCK_MAX_ATTEMPTS {
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(mut f) => {
                    let _ = writeln!(f, "pid={}", std::process::id());
                    return Ok(Self { path: lock_path });
                }
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                    if is_stale_lock(&lock_path) {
                        let _ = std::fs::remove_file(&lock_path);
                        continue;
                    }
                    if attempt + 1 < LOCK_MAX_ATTEMPTS {
                        std::thread::sleep(Duration::from_millis(LOCK_RETRY_MS));
                    }
                }
                Err(err) => {
                    return Err(StorageError::new(format!(
                        "Kunde inte skapa fillås {}: {err}",
                        lock_path.display()
                    )));
                }
            }
        }
        Err(StorageError::new(format!(
            "Fillås upptaget för {} (timeout).",
            target.display()
        )))
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn is_stale_lock(lock_path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(lock_path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age > Duration::from_secs(LOCK_STALE_SECS))
}

pub fn mutate_arch_atomic<F, T>(arch_path: &Path, mutator: F) -> Result<T, StorageError>
where
    F: FnOnce(&ArchSpec) -> Result<(ArchSpec, T), String>,
{
    if !arch_path.is_file() {
        return Err(StorageError::new(format!(
            "Kunde inte läsa arch.json ({}): filen finns inte.",
            arch_path.display()
        )));
    }
    let _lock = FileLock::acquire(arch_path)?;
    let spec = load_arch_spec(arch_path)?;
    let (next_spec, outcome) = mutator(&spec).map_err(StorageError::new)?;
    write_arch_atomic(arch_path, &next_spec)?;
    Ok(outcome)
}

pub fn load_proposals(proposals_dir: &Path) -> Result<Vec<ProposalSpec>, StorageError> {
    if !proposals_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries: Vec<PathBuf> = Vec::new();
    let rd = std::fs::read_dir(proposals_dir).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte läsa förslagsmapp {}: {e}",
            proposals_dir.display()
        ))
    })?;
    for entry in rd {
        let entry = entry.map_err(|e| {
            StorageError::new(format!(
                "Fel vid läsning av förslagsmapp {}: {e}",
                proposals_dir.display()
            ))
        })?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            entries.push(path);
        }
    }
    entries.sort();

    let mut out = Vec::with_capacity(entries.len());
    for path in entries {
        let raw = std::fs::read_to_string(&path).map_err(|e| {
            StorageError::new(format!("Kunde inte läsa förslag {}: {e}", path.display()))
        })?;
        let prop = ProposalSpec::from_json_str(&raw)
            .map_err(|e| StorageError::new(format!("{}: {e}", path.display())))?;
        out.push(prop);
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

pub fn load_proposal(proposals_dir: &Path, id: &str) -> Result<ProposalSpec, StorageError> {
    let path = proposal_file_path(proposals_dir, id)?;
    let raw = std::fs::read_to_string(&path).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte läsa förslag '{}' ({}): {e}",
            id.trim(),
            path.display()
        ))
    })?;
    ProposalSpec::from_json_str(&raw).map_err(|e| StorageError::new(e.to_string()))
}

pub fn write_proposal_atomic(
    proposals_dir: &Path,
    proposal: &ProposalSpec,
) -> Result<PathBuf, StorageError> {
    proposal
        .validate()
        .map_err(|e| StorageError::new(e.to_string()))?;
    let path = proposal_file_path(proposals_dir, &proposal.id)?;
    let _lock = FileLock::acquire(&path)?;
    let json = proposal
        .to_canonical_json()
        .map_err(|e| StorageError::new(e.to_string()))?;
    write_bytes_atomic(&path, json.as_bytes())?;
    Ok(path)
}

pub fn delete_proposal(proposals_dir: &Path, id: &str) -> Result<(), StorageError> {
    let path = proposal_file_path(proposals_dir, id)?;
    if !path.is_file() {
        return Err(StorageError::new(format!(
            "Förslag '{}' finns inte ({}).",
            id.trim(),
            path.display()
        )));
    }
    let _lock = FileLock::acquire(&path)?;
    std::fs::remove_file(&path).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte ta bort förslag '{}' ({}): {e}",
            id.trim(),
            path.display()
        ))
    })
}

fn proposal_file_path(proposals_dir: &Path, id: &str) -> Result<PathBuf, StorageError> {
    let trimmed = id.trim();
    if !is_valid_id(trimmed) || trimmed != id {
        return Err(StorageError::new(format!(
            "Ogiltigt förslags-id '{id}': använd bara bokstäver, siffror, '_' eller '-'."
        )));
    }
    Ok(proposals_dir.join(format!("{trimmed}.json")))
}
