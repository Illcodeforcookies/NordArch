use crate::schema::{
    normalize_rel_path, strip_utf8_bom, ArchSpec, LayoutSpec, ObservedFile, ObservedSnapshot,
};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use walkdir::{DirEntry, WalkDir};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".nordarch",
    "dist",
    "build",
    "bin",
    "obj",
    ".pytest_cache",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

impl StorageError {
    fn new(message: impl Into<String>) -> Self {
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

pub fn load_arch_spec(path: &Path) -> Result<ArchSpec, StorageError> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        StorageError::new(format!("Kunde inte läsa arch.json ({}): {e}", path.display()))
    })?;
    ArchSpec::from_json_str(&raw).map_err(|e| StorageError::new(e.to_string()))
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
    write_json_atomic(path, layout)
}

pub fn write_observed_cache_atomic(
    path: &Path,
    snapshot: &ObservedSnapshot,
) -> Result<(), StorageError> {
    write_json_atomic(path, snapshot)
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let mut json = serde_json::to_string_pretty(value)
        .map_err(|e| StorageError::new(format!("Kunde inte serialisera JSON: {e}")))?;
    json.push('\n');
    write_bytes_atomic(path, json.as_bytes())
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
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

pub fn collect_project_files(
    project_root: &Path,
    spec: &ArchSpec,
) -> Result<Vec<ObservedFile>, StorageError> {
    if !project_root.is_dir() {
        return Err(StorageError::new(format!(
            "Projektrot finns inte eller är inte en mapp: {}",
            project_root.display()
        )));
    }

    let matchers = compile_block_matchers(spec)?;
    let mut discovered: BTreeMap<String, PathBuf> = BTreeMap::new();

    for raw_root in &spec.meta.roots {
        let norm_root = normalize_rel_path(raw_root);
        let root_dir = if norm_root == "." {
            project_root.to_path_buf()
        } else {
            project_root.join(&norm_root)
        };
        if !root_dir.is_dir() {
            continue;
        }

        let walker = WalkDir::new(&root_dir)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !is_ignored_dir(e));

        for entry in walker {
            let entry = entry.map_err(|e| {
                StorageError::new(format!(
                    "Fel vid läsning av {}: {e}",
                    root_dir.display()
                ))
            })?;
            if !entry.file_type().is_file() {
                continue;
            }
            let rel = entry
                .path()
                .strip_prefix(project_root)
                .map_err(|e| {
                    StorageError::new(format!(
                        "Kunde inte beräkna relativ sökväg för {}: {e}",
                        entry.path().display()
                    ))
                })?
                .to_string_lossy();
            let norm_rel = normalize_rel_path(&rel);
            discovered.insert(norm_rel, entry.path().to_path_buf());
        }
    }

    let mut out = Vec::with_capacity(discovered.len());
    for (rel_path, full_path) in discovered {
        let lines = count_file_lines(&full_path)?;
        let block_id = match_block_id(&rel_path, &matchers);
        out.push(ObservedFile {
            path: rel_path,
            lines,
            block_id,
            imports: Vec::new(),
            reexports: Vec::new(),
            symbols: Vec::new(),
        });
    }
    Ok(out)
}

fn is_ignored_dir(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    IGNORED_DIRS.contains(&name)
}

fn count_file_lines(path: &Path) -> Result<usize, StorageError> {
    let bytes = std::fs::read(path).map_err(|e| {
        StorageError::new(format!("Kunde inte läsa fil {}: {e}", path.display()))
    })?;
    if bytes.is_empty() {
        return Ok(0);
    }
    match std::str::from_utf8(&bytes) {
        Ok(text) => Ok(text.lines().count()),
        Err(_) => Ok(bytes.iter().filter(|&&b| b == b'\n').count()),
    }
}

fn compile_block_matchers(spec: &ArchSpec) -> Result<Vec<(String, GlobSet)>, StorageError> {
    let mut blocks: Vec<&crate::schema::BlockSpec> = spec.blocks.iter().collect();
    blocks.sort_by(|a, b| a.id.cmp(&b.id));

    let mut matchers = Vec::with_capacity(blocks.len());
    for block in blocks {
        let mut builder = GlobSetBuilder::new();
        for pat in &block.paths {
            let norm_pat = normalize_rel_path(pat);
            let glob = GlobBuilder::new(&norm_pat)
                .literal_separator(true)
                .build()
                .map_err(|e| {
                    StorageError::new(format!(
                        "Ogiltigt globmönster '{norm_pat}' i kloss '{}': {e}",
                        block.id
                    ))
                })?;
            builder.add(glob);
        }
        let set = builder.build().map_err(|e| {
            StorageError::new(format!(
                "Kunde inte bygga globset för kloss '{}': {e}",
                block.id
            ))
        })?;
        matchers.push((block.id.clone(), set));
    }
    Ok(matchers)
}

fn match_block_id(rel_path: &str, matchers: &[(String, GlobSet)]) -> Option<String> {
    for (id, set) in matchers {
        if set.is_match(rel_path) {
            return Some(id.clone());
        }
    }
    None
}
