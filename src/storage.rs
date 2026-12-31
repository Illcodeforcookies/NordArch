use crate::analyzer::{BlockMatcher, CanonicalCompiledRules, ExcludeMatcher};
use crate::scanner_cs::parse_csproj_usings;
use crate::schema::{
    canonical_rules_hash, normalize_rel_path, strip_utf8_bom, ArchSpec, CanonicalBlockSpec,
    MissionSpec, ObservedCsProject, ObservedFile, ObservedSnapshot, ObservedSolution,
    ObservedTestFile, PerfReport, PortfolioReport, OBSERVED_SCANNER_VERSION,
};
#[path = "storage_docs.rs"]
mod storage_docs;
#[path = "storage_fingerprint.rs"]
mod storage_fingerprint;
#[path = "storage_git.rs"]
mod storage_git;
#[path = "storage_git_cache.rs"]
mod storage_git_cache;
#[path = "storage_heat.rs"]
mod storage_heat;
#[path = "storage_includes.rs"]
mod storage_includes;
#[path = "storage_learnings.rs"]
mod storage_learnings;
#[path = "storage_mission.rs"]
mod storage_mission;
#[path = "storage_perf.rs"]
mod storage_perf;
#[path = "storage_portfolio.rs"]
mod storage_portfolio;
#[path = "storage_scan.rs"]
mod storage_scan;
#[path = "storage_setup.rs"]
mod storage_setup;
#[path = "storage_trend.rs"]
mod storage_trend;
#[path = "storage_write.rs"]
mod storage_write;

pub use storage_docs::{discover_init_inputs, observe_spec_docs, write_arch_atomic};
pub use storage_fingerprint::{
    compute_workspace_fingerprint, compute_workspace_fingerprint_for_spec, WorkspaceFingerprint,
};
pub use storage_git::{
    is_git_repo, load_git_baseline, load_git_file_text, resolve_default_base_ref, validate_git_ref,
};
pub use storage_heat::{collect_git_heat_commits, MAX_HEAT_DAYS};
pub use storage_includes::{
    infer_project_root, load_arch_spec_in_root, mutate_arch_atomic, mutate_arch_atomic_in_root,
};
pub use storage_learnings::{
    append_block_learning_md, discover_unindexed_docs, load_block_learnings,
};
use storage_learnings::discover_unindexed_docs_with_exclude;
use storage_scan::{
    apply_cs_projects_to_files, count_bytes_lines, detect_enabled_language, is_excluded_dir_entry,
    is_ignored_dir, is_pure_test_path, join_rel_os_path, load_project_test_files,
    load_solutions_in_root, scan_bytes_to_observed, EnabledLangs, IGNORED_DIRS,
};
pub use storage_setup::{
    apply_setup_plan, canonical_clean_path, default_user_prefs_path, inspect_setup_state,
    load_user_prefs, normalize_root_key, record_recent_project, save_user_prefs_atomic,
    RecentProject, UserPrefsSpec,
};
pub use storage_trend::{collect_git_trend_points, collect_git_trend_points_with_fallback_spec};
pub use storage_write::{
    delete_proposal, load_layout_spec, load_proposal, load_proposals, write_layout_atomic,
    write_observed_cache_atomic, write_proposal_atomic, StorageError,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

struct DiscoveredFile {
    full_path: PathBuf,
    size_bytes: u64,
    mtime_ns: u128,
}

pub fn load_arch_spec(path: &Path) -> Result<ArchSpec, StorageError> {
    load_arch_spec_in_root(&infer_project_root(path), path)
}

pub fn load_git_baseline_cached(
    project_root: &Path,
    arch_path: &Path,
    base_ref: &str,
    cache_dir: Option<&Path>,
) -> Result<(String, ArchSpec, ObservedSnapshot), StorageError> {
    storage_git_cache::load_git_baseline_cached(project_root, arch_path, base_ref, cache_dir)
}

pub fn load_git_baseline_cached_with_canonical(
    project_root: &Path,
    arch_path: &Path,
    base_ref: &str,
    extra_canonical: &[CanonicalBlockSpec],
    cache_dir: Option<&Path>,
) -> Result<(String, ArchSpec, ObservedSnapshot), StorageError> {
    storage_git_cache::load_git_baseline_cached_with_canonical(
        project_root,
        arch_path,
        base_ref,
        extra_canonical,
        cache_dir,
    )
}

pub fn collect_portfolio_report(
    current_root: &Path,
    projects: &[RecentProject],
) -> PortfolioReport {
    storage_portfolio::collect_portfolio_report(current_root, projects)
}

pub fn load_mission_spec(project_root: &Path) -> Result<Option<MissionSpec>, StorageError> {
    storage_mission::load_mission_spec(project_root)
}

pub fn write_mission_atomic(
    project_root: &Path,
    spec: &MissionSpec,
) -> Result<PathBuf, StorageError> {
    storage_mission::write_mission_atomic(project_root, spec)
}

pub fn clear_mission_file(project_root: &Path) -> Result<bool, StorageError> {
    storage_mission::clear_mission_file(project_root)
}

pub fn collect_git_changed_files(
    project_root: &Path,
    base_ref: Option<&str>,
) -> Result<Vec<String>, StorageError> {
    storage_mission::collect_git_changed_files(project_root, base_ref)
}

pub fn load_perf_report(project_root: &Path) -> Result<Option<PerfReport>, StorageError> {
    storage_perf::load_perf_report(project_root)
}

pub fn load_or_scan_project(
    project_root: &Path,
    spec: &ArchSpec,
    cache_path: Option<&Path>,
) -> Result<ObservedSnapshot, StorageError> {
    let discovered = discover_project_files(project_root, spec, true)?;
    let matcher = BlockMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;
    let exclude = ExcludeMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;
    let rules_hash = canonical_rules_hash(&spec.canonical_blocks);
    let canonical_rules = if spec.canonical_blocks.is_empty() {
        None
    } else {
        Some(CanonicalCompiledRules::new(spec).map_err(|e| StorageError::new(e.to_string()))?)
    };
    let mut cache = load_observed_cache(cache_path, &spec.meta.project, &rules_hash);
    let cached_file_count = cache.files.len();

    let lang_flags = EnabledLangs::from_spec(&spec.meta.languages);
    let (cs_projects, cs_proj_dirty) = load_cs_projects(
        project_root,
        spec,
        &discovered,
        &cache.cs_projects,
        &lang_flags,
        &exclude,
    )?;
    let solutions = load_solutions_in_root(project_root, &lang_flags, &exclude);
    let solutions_dirty = solutions != cache.solutions;
    let (test_files, tests_dirty) = load_project_test_files(
        project_root,
        &spec.meta.roots,
        &lang_flags,
        &exclude,
        &cache.test_files,
    );

    let mut out_files = Vec::with_capacity(discovered.len());
    let mut cache_dirty = !cache.valid || cs_proj_dirty || solutions_dirty || tests_dirty;
    let mut matched_cache_entries = 0usize;

    for (rel_path, info) in discovered {
        let lang = detect_enabled_language(&rel_path, &lang_flags);
        let block_id = matcher.match_path(&rel_path);
        if lang.is_none() && block_id.is_none() {
            continue;
        }

        if let Some(mut reused) = cache.files.remove(&rel_path) {
            if reused.size_bytes == info.size_bytes
                && reused.mtime_ns == info.mtime_ns
                && reused.language.as_deref() == lang
            {
                matched_cache_entries += 1;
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
            canonical_rules.as_ref(),
        )?;
        out_files.push(observed);
    }

    if matched_cache_entries != cached_file_count {
        cache_dirty = true;
    }
    if cs_proj_dirty || !cs_projects.is_empty() {
        apply_cs_projects_to_files(&mut out_files, &cs_projects);
    }

    let docs = observe_spec_docs(project_root, spec);
    let unindexed_docs = discover_unindexed_docs_with_exclude(project_root, spec, &exclude);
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
        canonical_rules_hash: rules_hash,
    };

    if cache_dirty {
        if let Some(cp) = cache_path {
            let _ = write_observed_cache_atomic(cp, &snapshot);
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
    exclude: &ExcludeMatcher,
) -> Result<(Vec<ObservedCsProject>, bool), StorageError> {
    if !lang_flags.cs {
        return Ok((Vec::new(), !cached.is_empty()));
    }
    let mut proj_files: BTreeMap<String, (PathBuf, u64, u128)> = BTreeMap::new();
    for (rel, info) in discovered {
        if rel.to_ascii_lowercase().ends_with(".csproj") && !exclude.is_excluded(rel) {
            proj_files.insert(rel.clone(), (info.full_path.clone(), info.size_bytes, info.mtime_ns));
        }
    }
    for raw_root in &spec.meta.roots {
        let mut cur = normalize_rel_path(raw_root);
        while !cur.is_empty() && cur != "." {
            let dir = join_rel_os_path(project_root, &cur);
            collect_csproj_in_dir(project_root, &dir, exclude, &mut proj_files);
            cur = cur.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_default();
        }
        collect_csproj_in_dir(project_root, project_root, exclude, &mut proj_files);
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
    exclude: &ExcludeMatcher,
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
        if exclude.is_excluded(&norm_rel) || out.contains_key(&norm_rel) {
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

    let exclude = ExcludeMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;
    let mut discovered: BTreeMap<String, DiscoveredFile> = BTreeMap::new();
    for raw_root in &spec.meta.roots {
        let norm_root = normalize_rel_path(raw_root);
        if norm_root != "." && exclude.is_excluded_dir(&norm_root) {
            continue;
        }
        let root_dir = join_rel_os_path(project_root, &norm_root);
        if !root_dir.is_dir() {
            continue;
        }

        let walker = WalkDir::new(&root_dir)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !is_ignored_dir(e) && !is_excluded_dir_entry(project_root, e, &exclude));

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
            if exclude.is_excluded(&norm_rel) || (skip_pure_tests && is_pure_test_path(&norm_rel)) {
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

#[derive(Default)]
struct ObservedCache {
    files: BTreeMap<String, ObservedFile>,
    cs_projects: BTreeMap<String, ObservedCsProject>,
    solutions: Vec<ObservedSolution>,
    test_files: BTreeMap<String, ObservedTestFile>,
    valid: bool,
}

fn load_observed_cache(
    cache_path: Option<&Path>,
    project: &str,
    expected_canonical_hash: &str,
) -> ObservedCache {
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
        || snap.canonical_rules_hash != expected_canonical_hash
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
    canonical: Option<&CanonicalCompiledRules>,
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
        canonical,
    ))
}
