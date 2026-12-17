use crate::schema::{is_valid_id, strip_utf8_bom, LayoutSpec, ObservedSnapshot, ProposalSpec};
use serde::Serialize;
use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

impl StorageError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for StorageError {}

const LOCK_MAX_ATTEMPTS: usize = 50;
const LOCK_RETRY_MS: u64 = 20;
const LOCK_STALE_SECS: u64 = 30;

pub(super) struct FileLock {
    path: PathBuf,
}

impl FileLock {
    pub(super) fn acquire(target: &Path) -> Result<Self, StorageError> {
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

pub fn load_layout_spec(path: &Path) -> Result<Option<LayoutSpec>, StorageError> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path).map_err(|e| {
        StorageError::new(format!("Kunde inte läsa layout ({}): {e}", path.display()))
    })?;
    let clean = strip_utf8_bom(&raw);
    let layout: LayoutSpec = serde_json::from_str(clean).map_err(|e| {
        StorageError::new(format!("Ogiltig layout-JSON ({}): {e}", path.display()))
    })?;
    Ok(Some(layout))
}

pub fn write_layout_atomic(path: &Path, layout: &LayoutSpec) -> Result<(), StorageError> {
    write_json_atomic(path, layout, true)
}

pub fn write_observed_cache_atomic(
    path: &Path,
    snapshot: &ObservedSnapshot,
) -> Result<(), StorageError> {
    write_json_atomic(path, snapshot, false)
}

fn write_json_atomic<T: Serialize>(
    path: &Path,
    value: &T,
    pretty: bool,
) -> Result<(), StorageError> {
    let mut json = if pretty {
        serde_json::to_string_pretty(value)
    } else {
        serde_json::to_string(value)
    }
    .map_err(|e| StorageError::new(format!("Kunde inte serialisera JSON: {e}")))?;
    json.push('\n');
    write_bytes_atomic(path, json.as_bytes())
}

pub(super) fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| {
        StorageError::new(format!("Kunde inte skapa mapp {}: {e}", parent.display()))
    })?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("nordarch");
    let seq = TMP_SEQ.fetch_add(1, Ordering::SeqCst);
    let tmp_path = parent.join(format!("{file_name}.{}.{}.tmp", std::process::id(), seq));

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(StorageError::new(format!(
            "Atomisk skrivning misslyckades till {}: {err}",
            path.display()
        )));
    }
    Ok(())
}
