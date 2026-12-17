use crate::analyzer::BlockMatcher;
use crate::scanner_cs::parse_csproj_usings;
use crate::schema::{
    normalize_rel_path, strip_utf8_bom, ArchSpec, LayoutSpec, ObservedCsProject, ObservedFile,
    ObservedSnapshot, ObservedSolution, ObservedTestFile, OBSERVED_SCANNER_VERSION,
};
#[path = "storage_docs.rs"]
mod storage_docs;
#[path = "storage_fingerprint.rs"]
mod storage_fingerprint;
#[path = "storage_git.rs"]
mod storage_git;
#[path = "storage_includes.rs"]
mod storage_includes;
#[path = "storage_learnings.rs"]
mod storage_learnings;
#[path = "storage_scan.rs"]
mod storage_scan;
#[path = "storage_setup.rs"]
mod storage_setup;
#[path = "storage_trend.rs"]
mod storage_trend;
#[path = "storage_write.rs"]
mod storage_write;

pub use storage_docs::{discover_init_inputs, observe_spec_docs, write_arch_atomic};
pub use storage_fingerprint::{compute_workspace_fingerprint, WorkspaceFingerprint};
pub use storage_git::{load_git_baseline, resolve_default_base_ref, validate_git_ref};
pub use storage_includes::{
    infer_project_root, load_arch_spec_in_root, mutate_arch_atomic, mutate_arch_atomic_in_root,
};
pub use storage_learnings::{
    append_block_learning_md, discover_unindexed_docs, load_block_learnings,
};
use storage_scan::{
    apply_cs_projects_to_files, count_bytes_lines, detect_enabled_language, detect_language_by_ext,
    is_ignored_dir, is_pure_test_path, load_project_test_files, load_solutions_in_root,
    scan_bytes_to_observed, EnabledLangs, IGNORED_DIRS,
};
pub use storage_setup::{
    apply_setup_plan, canonical_clean_path, default_user_prefs_path, inspect_setup_state,
    load_user_prefs, normalize_root_key, record_recent_project, save_user_prefs_atomic,
    RecentProject, UserPrefsSpec,
};
pub use storage_trend::collect_git_trend_points;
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
use walkdir::WalkDir;

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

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
    let cache = load_observed_cache(cache_path, &spec.meta.project);

    let lang_flags = EnabledLangs::from_spec(&spec.meta.languages);
    let (cs_projects, cs_proj_dirty) =
        load_cs_projects(project_root, spec, &discovered, &cache.cs_projects, &lang_flags)?;
    let solutions = load_solutions_in_root(project_root, &lang_flags);
    let solutions_dirty = solutions != cache.solutions;
    let (test_files, tests_dirty) =
        load_project_test_files(project_root, &spec.meta.roots, &lang_flags, &cache.test_files);

    let mut out_files = Vec::with_capacity(discovered.len());
    let mut cache_dirty = !cache.valid || cs_proj_dirty || solutions_dirty || tests_dirty;
    let mut matched_cache_entries = 0usize;

    for (rel_path, info) in discovered {
        let lang = detect_enabled_language(&rel_path, &lang_flags);
        let block_id = matcher.match_path(&rel_path);
        if lang.is_none() && block_id.is_none() {
            continue;
        }

        if let Some(prev) = cache.files.get(&rel_path) {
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

    if matched_cache_entries != cache.files.len() {
        cache_dirty = true;
    }
    if cs_proj_dirty || !cs_projects.is_empty() {
        apply_cs_projects_to_files(&mut out_files, &cs_projects);
    }

    let docs = observe_spec_docs(project_root, spec);
    let unindexed_docs = discover_unindexed_docs(project_root, spec);
    let snapshot = ObservedSnapshot {
        schema_version: 1,
        scanner_version: OBSERVED_SCANNER_VERSION,
        project: spec.meta.project.clone(),
        files: out_files,
        docs,
        unindexed_docs,
        cs_projects,
        solutions,
        test_files,
    };

    if cache_dirty {
        if let Some(cp) = cache_path {
            write_observed_cache_atomic(cp, &snapshot)?;
        }
    }

    Ok(snapshot)
}

fn load_cs_projects(
    project_root: &Path,
    spec: &ArchSpec,
    discovered: &BTreeMap<String, DiscoveredFile>,
    cached: &BTreeMap<String, ObservedCsProject>,
    lang_flags: &EnabledLangs,
) -> Result<(Vec<ObservedCsProject>, bool), StorageError> {
    if !lang_flags.cs {
        return Ok((Vec::new(), !cached.is_empty()));
    }
    let mut proj_files: BTreeMap<String, (PathBuf, u64, u128)> = BTreeMap::new();
    for (rel, info) in discovered {
        if rel.to_ascii_lowercase().ends_with(".csproj") {
            proj_files.insert(rel.clone(), (info.full_path.clone(), info.size_bytes, info.mtime_ns));
        }
    }
    for raw_root in &spec.meta.roots {
        let mut cur = normalize_rel_path(raw_root);
        while !cur.is_empty() && cur != "." {
            let dir = join_rel_os_path(project_root, &cur);
            collect_csproj_in_dir(project_root, &dir, &mut proj_files);
            cur = cur.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_default();
        }
        collect_csproj_in_dir(project_root, project_root, &mut proj_files);
    }

    let mut out = Vec::with_capacity(proj_files.len());
    let mut dirty = false;
    let mut matched = 0usize;
    for (rel_path, (full_path, size_bytes, mtime_ns)) in proj_files {
        if let Some(prev) = cached.get(&rel_path) {
            if prev.size_bytes == size_bytes && prev.mtime_ns == mtime_ns {
                matched += 1;
                out.push(prev.clone());
                continue;
            }
        }
        dirty = true;
        let raw = std::fs::read_to_string(&full_path).map_err(|e| {
            StorageError::new(format!("Kunde inte läsa .csproj {}: {e}", full_path.display()))
        })?;
        let info = parse_csproj_usings(&rel_path, &raw);
        out.push(ObservedCsProject {
            path: info.path,
            dir: info.dir,
            size_bytes,
            mtime_ns,
            global_usings: info.global_usings,
            removed_usings: info.removed_usings,
            project_refs: info.project_refs,
        });
    }
    if matched != cached.len() {
        dirty = true;
    }
    Ok((out, dirty))
}

fn collect_csproj_in_dir(
    project_root: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, (PathBuf, u64, u128)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let is_csproj = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("csproj"));
        if !is_csproj {
            continue;
        }
        let Ok(rel) = p.strip_prefix(project_root) else {
            continue;
        };
        let norm_rel = normalize_rel_path(&rel.to_string_lossy());
        if out.contains_key(&norm_rel) {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let mtime_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            out.insert(norm_rel, (p, meta.len(), mtime_ns));
        }
    }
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

#[derive(Default)]
struct ObservedCache {
    files: BTreeMap<String, ObservedFile>,
    cs_projects: BTreeMap<String, ObservedCsProject>,
    solutions: Vec<ObservedSolution>,
    test_files: BTreeMap<String, ObservedTestFile>,
    valid: bool,
}

fn load_observed_cache(cache_path: Option<&Path>, project: &str) -> ObservedCache {
    let Some(path) = cache_path else {
        return ObservedCache::default();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return ObservedCache::default();
    };
    let clean = strip_utf8_bom(&raw);
    let Ok(snap) = serde_json::from_str::<ObservedSnapshot>(clean) else {
        return ObservedCache::default();
    };
    if snap.schema_version != 1
        || snap.scanner_version != OBSERVED_SCANNER_VERSION
        || snap.project != project
    {
        return ObservedCache::default();
    }
    let files = snap
        .files
        .into_iter()
        .map(|f| (normalize_rel_path(&f.path), f))
        .collect();
    let cs_projects = snap
        .cs_projects
        .into_iter()
        .map(|p| (normalize_rel_path(&p.path), p))
        .collect();
    let solutions = snap.solutions;
    let test_files = snap
        .test_files
        .into_iter()
        .map(|t| (normalize_rel_path(&t.path), t))
        .collect();
    ObservedCache {
        files,
        cs_projects,
        solutions,
        test_files,
        valid: true,
    }
}

fn scan_single_file(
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
