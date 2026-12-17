use crate::analyzer::BlockMatcher;
use crate::scanner_cs::scan_csharp_source;
use crate::scanner_py::scan_python_source;
use crate::scanner_rs::scan_rust_source;
use crate::scanner_ts::scan_ts_source;
use crate::schema::{
    normalize_rel_path, strip_utf8_bom, ArchSpec, LayoutSpec, ObservedFile, ObservedSnapshot,
    OBSERVED_SCANNER_VERSION,
};
#[path = "storage_docs.rs"]
mod storage_docs;
#[path = "storage_git.rs"]
mod storage_git;
#[path = "storage_includes.rs"]
mod storage_includes;
#[path = "storage_write.rs"]
mod storage_write;

pub use storage_docs::{discover_init_inputs, observe_spec_docs, write_arch_atomic};
pub use storage_git::{load_git_baseline, resolve_default_base_ref, validate_git_ref};
pub use storage_includes::{
    infer_project_root, load_arch_spec_in_root, mutate_arch_atomic, mutate_arch_atomic_in_root,
};
pub use storage_write::{
    delete_proposal, load_proposal, load_proposals, write_proposal_atomic,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;
use walkdir::{DirEntry, WalkDir};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub(super) const IGNORED_DIRS: &[&str] = &[
    ".git", "target", "node_modules", ".venv", "venv", "__pycache__",
    ".nordarch", "dist", "build", "bin", "obj", ".pytest_cache",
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

struct DiscoveredFile {
    full_path: PathBuf,
    size_bytes: u64,
    mtime_ns: u128,
}

pub fn load_arch_spec(path: &Path) -> Result<ArchSpec, StorageError> {
    load_arch_spec_in_root(&infer_project_root(path), path)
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

pub fn load_or_scan_project(
    project_root: &Path,
    spec: &ArchSpec,
    cache_path: Option<&Path>,
) -> Result<ObservedSnapshot, StorageError> {
    let discovered = discover_project_files(project_root, spec, true)?;
    let matcher = BlockMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;
    let (cached_files, cache_valid) = load_observed_cache(cache_path, &spec.meta.project);

    let lang_flags = EnabledLangs::from_spec(&spec.meta.languages);

    let mut out_files = Vec::with_capacity(discovered.len());
    let mut cache_dirty = !cache_valid;
    let mut matched_cache_entries = 0usize;

    for (rel_path, info) in discovered {
        let lang = detect_enabled_language(&rel_path, &lang_flags);
        let block_id = matcher.match_path(&rel_path);
        if lang.is_none() && block_id.is_none() {
            continue;
        }

        if let Some(prev) = cached_files.get(&rel_path) {
            if prev.size_bytes == info.size_bytes
                && prev.mtime_ns == info.mtime_ns
                && prev.language.as_deref() == lang
            {
                matched_cache_entries += 1;
                let mut reused = prev.clone();
                if reused.block_id != block_id {
                    reused.block_id = block_id;
                    cache_dirty = true;
                }
                out_files.push(reused);
                continue;
            }
        }

        cache_dirty = true;
        let observed = scan_single_file(
            &rel_path,
            &info.full_path,
            block_id,
            lang,
            info.size_bytes,
            info.mtime_ns,
        )?;
        out_files.push(observed);
    }

    if matched_cache_entries != cached_files.len() {
        cache_dirty = true;
    }

    let docs = observe_spec_docs(project_root, spec);
    let snapshot = ObservedSnapshot {
        schema_version: 1,
        scanner_version: OBSERVED_SCANNER_VERSION,
        project: spec.meta.project.clone(),
        files: out_files,
        docs,
    };

    if cache_dirty {
        if let Some(cp) = cache_path {
            write_observed_cache_atomic(cp, &snapshot)?;
        }
    }

    Ok(snapshot)
}

pub fn collect_project_files(
    project_root: &Path,
    spec: &ArchSpec,
) -> Result<Vec<ObservedFile>, StorageError> {
    let discovered = discover_project_files(project_root, spec, false)?;
    let matcher = BlockMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;

    let mut out = Vec::with_capacity(discovered.len());
    for (rel_path, info) in discovered {
        let bytes = std::fs::read(&info.full_path).map_err(|e| {
            StorageError::new(format!("Kunde inte läsa fil {}: {e}", info.full_path.display()))
        })?;
        let lines = count_bytes_lines(&bytes);
        let block_id = matcher.match_path(&rel_path);
        out.push(ObservedFile {
            path: rel_path,
            lines,
            block_id,
            size_bytes: info.size_bytes,
            mtime_ns: info.mtime_ns,
            ..ObservedFile::default()
        });
    }
    Ok(out)
}

fn discover_project_files(
    project_root: &Path,
    spec: &ArchSpec,
    skip_pure_tests: bool,
) -> Result<BTreeMap<String, DiscoveredFile>, StorageError> {
    if !project_root.is_dir() {
        return Err(StorageError::new(format!(
            "Projektrot finns inte eller är inte en mapp: {}",
            project_root.display()
        )));
    }

    let mut discovered: BTreeMap<String, DiscoveredFile> = BTreeMap::new();
    for raw_root in &spec.meta.roots {
        let norm_root = normalize_rel_path(raw_root);
        let root_dir = join_rel_os_path(project_root, &norm_root);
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
            if skip_pure_tests && is_pure_test_path(&norm_rel) {
                continue;
            }

            let meta = entry.metadata().map_err(|e| {
                StorageError::new(format!(
                    "Kunde inte läsa filmetadata för {}: {e}",
                    entry.path().display()
                ))
            })?;
            let mtime_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            discovered.insert(
                norm_rel,
                DiscoveredFile {
                    full_path: entry.path().to_path_buf(),
                    size_bytes: meta.len(),
                    mtime_ns,
                },
            );
        }
    }
    Ok(discovered)
}

pub(super) fn join_rel_os_path(base: &Path, norm_rel: &str) -> PathBuf {
    if norm_rel == "." {
        return base.to_path_buf();
    }
    let mut out = base.to_path_buf();
    for seg in norm_rel.split('/').filter(|s| !s.is_empty() && *s != ".") {
        out.push(seg);
    }
    out
}

fn load_observed_cache(
    cache_path: Option<&Path>,
    project: &str,
) -> (BTreeMap<String, ObservedFile>, bool) {
    let Some(path) = cache_path else {
        return (BTreeMap::new(), false);
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (BTreeMap::new(), false);
    };
    let clean = strip_utf8_bom(&raw);
    let Ok(snap) = serde_json::from_str::<ObservedSnapshot>(clean) else {
        return (BTreeMap::new(), false);
    };
    if snap.schema_version != 1
        || snap.scanner_version != OBSERVED_SCANNER_VERSION
        || snap.project != project
    {
        return (BTreeMap::new(), false);
    }
    let map = snap
        .files
        .into_iter()
        .map(|f| (normalize_rel_path(&f.path), f))
        .collect();
    (map, true)
}

pub(super) fn scan_single_file(
    rel_path: &str,
    full_path: &Path,
    block_id: Option<String>,
    lang: Option<&str>,
    size_bytes: u64,
    mtime_ns: u128,
) -> Result<ObservedFile, StorageError> {
    let bytes = std::fs::read(full_path).map_err(|e| {
        StorageError::new(format!("Kunde inte läsa fil {}: {e}", full_path.display()))
    })?;
    Ok(scan_bytes_to_observed(
        rel_path,
        &bytes,
        block_id,
        lang,
        size_bytes,
        mtime_ns,
    ))
}

pub(super) fn scan_bytes_to_observed(
    rel_path: &str,
    bytes: &[u8],
    block_id: Option<String>,
    lang: Option<&str>,
    size_bytes: u64,
    mtime_ns: u128,
) -> ObservedFile {
    let lines = count_bytes_lines(bytes);

    let Some(lang_str) = lang else {
        return ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: None,
            size_bytes,
            mtime_ns,
            ..ObservedFile::default()
        };
    };

    let Ok(source) = std::str::from_utf8(bytes) else {
        return ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: Some(lang_str.to_string()),
            size_bytes,
            mtime_ns,
            parse_error: Some("Ogiltig UTF-8 i källfil".to_string()),
            ..ObservedFile::default()
        };
    };

    let scanned = match lang_str {
        "python" => scan_python_source(rel_path, source),
        "rust" => scan_rust_source(rel_path, source),
        "csharp" => scan_csharp_source(rel_path, source),
        "typescript" | "javascript" => scan_ts_source(rel_path, source),
        _ => unreachable!(),
    };

    match scanned {
        Ok(res) => ObservedFile {
            path: res.path,
            lines,
            block_id,
            language: Some(res.language),
            size_bytes,
            mtime_ns,
            imports: res.imports,
            reexports: res.reexports,
            modules: res.modules,
            symbols: res.symbols,
            ignored_test_items: res.ignored_test_items,
            parse_error: None,
        },
        Err(err) => ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: Some(lang_str.to_string()),
            size_bytes,
            mtime_ns,
            parse_error: Some(err.message),
            ..ObservedFile::default()
        },
    }
}

pub(super) struct EnabledLangs { py: bool, rs: bool, cs: bool, ts: bool, js: bool }

impl EnabledLangs {
    pub(super) fn from_spec(langs: &[String]) -> Self {
        if langs.is_empty() {
            return Self { py: true, rs: true, cs: true, ts: true, js: true };
        }
        let has = |keys: &[&str]| {
            langs.iter().any(|l| keys.iter().any(|k| l.eq_ignore_ascii_case(k)))
        };
        Self {
            py: has(&["python", "py"]),
            rs: has(&["rust", "rs"]),
            cs: has(&["csharp", "c#", "cs"]),
            ts: has(&["typescript", "ts"]),
            js: has(&["javascript", "js"]),
        }
    }
}

pub(super) fn detect_enabled_language(rel_path: &str, flags: &EnabledLangs) -> Option<&'static str> {
    let lower = rel_path.to_ascii_lowercase();
    if flags.py && lower.ends_with(".py") {
        Some("python")
    } else if flags.rs && lower.ends_with(".rs") {
        Some("rust")
    } else if flags.cs && lower.ends_with(".cs") {
        Some("csharp")
    } else if flags.ts && has_any_suffix(&lower, &[".ts", ".tsx", ".mts", ".cts"]) {
        Some("typescript")
    } else if flags.js && has_any_suffix(&lower, &[".js", ".jsx", ".mjs", ".cjs"]) {
        Some("javascript")
    } else {
        None
    }
}

fn has_any_suffix(s: &str, exts: &[&str]) -> bool {
    exts.iter().any(|e| s.ends_with(e))
}

pub(super) fn detect_language_by_ext(norm_rel: &str) -> Option<&'static str> {
    detect_enabled_language(norm_rel, &EnabledLangs::from_spec(&[]))
}

pub(super) fn is_pure_test_path(norm_rel: &str) -> bool {
    let lower = norm_rel.to_ascii_lowercase();
    if lower.starts_with("tests/")
        || lower.contains("/tests/")
        || lower.starts_with("__tests__/")
        || lower.contains("/__tests__/")
    {
        return true;
    }
    let parts: Vec<&str> = lower.split('/').collect();
    if parts.len() > 1
        && parts[..parts.len() - 1]
            .iter()
            .any(|seg| seg.ends_with(".tests") || seg.ends_with(".test"))
    {
        return true;
    }
    if let Some(fname) = parts.last() {
        for ext in [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"] {
            if let Some(stem) = fname.strip_suffix(ext) {
                if stem.ends_with(".test") || stem.ends_with(".spec") {
                    return true;
                }
            }
        }
    }
    false
}

pub(super) fn is_ignored_dir(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    IGNORED_DIRS.contains(&name)
}

fn count_bytes_lines(bytes: &[u8]) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.lines().count(),
        Err(_) => bytes.iter().filter(|&&b| b == b'\n').count(),
    }
}
