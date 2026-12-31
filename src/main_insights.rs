use nordarch::agent_format::{
    format_diff, format_dupes, format_heat, format_hotspots, format_review, format_state,
    format_trend, FormatOptions,
};
use nordarch::analyzer::{
    build_trend_report, compute_arch_diff, compute_dupes_from_files, compute_heat_report,
    compute_hotspots_report, compute_review_report, compute_state_report,
    evaluate_architecture_with_docs, qualified_fn_name, ArchitectureAnalysis, DupesOptions,
    ExcludeMatcher, ReviewVerdict, StateKindFilter, DEFAULT_DUPE_LIMIT,
    DEFAULT_DUPE_STRICT_THRESHOLD_PCT, DEFAULT_DUPE_THRESHOLD_PCT, DEFAULT_HEAT_DAYS,
    DEFAULT_HOTSPOTS_LIMIT, DEFAULT_MIN_SHARED_COMMITS, DEFAULT_STATE_LIMIT,
};
use crate::main_args::CliFlags;
use nordarch::schema::{
    is_safe_rel_path, normalize_rel_path, CanonicalSeverity, ObservedTestFile, Severity,
};
use nordarch::storage::{
    collect_git_changed_files, collect_git_heat_commits, collect_git_trend_points, is_git_repo,
    load_arch_spec_in_root, load_git_baseline_cached, load_git_baseline_cached_with_canonical,
    load_or_scan_project, resolve_default_base_ref,
};
use std::collections::BTreeSet;
use std::path::Path;

fn load_baseline_and_current(
    project_root: &Path,
    arch_path: &Path,
    cache_path: Option<&Path>,
    flags: &CliFlags,
) -> Result<(String, ArchitectureAnalysis, ArchitectureAnalysis, Vec<ObservedTestFile>), String> {
    let base_ref = match flags.base.clone() {
        Some(r) => r,
        None => resolve_default_base_ref(project_root).map_err(|e| e.to_string())?,
    };
    let git_cache_dir = if flags.root.is_none() && cache_path.is_some() {
        Some(project_root.join(".nordarch").join("git_cache"))
    } else {
        None
    };
    let cur_spec = load_arch_spec_in_root(project_root, arch_path).map_err(|e| e.to_string())?;
    let (resolved_ref, base_spec, base_snap) = load_git_baseline_cached_with_canonical(
        project_root,
        arch_path,
        &base_ref,
        &cur_spec.canonical_blocks,
        git_cache_dir.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    let base_eval = evaluate_architecture_with_docs(
        &base_spec,
        &base_snap.files,
        &base_snap.docs,
        flags.strict,
    )
    .map_err(|e| e.to_string())?;
    let cur_snap =
        load_or_scan_project(project_root, &cur_spec, cache_path).map_err(|e| e.to_string())?;
    let cur_eval = evaluate_architecture_with_docs(
        &cur_spec,
        &cur_snap.files,
        &cur_snap.docs,
        flags.strict,
    )
    .map_err(|e| e.to_string())?;
    Ok((resolved_ref, base_eval, cur_eval, cur_snap.test_files))
}

pub(crate) fn run_diff(
    project_root: &Path,
    arch_path: &Path,
    cache_path: Option<&Path>,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let (resolved_ref, base_eval, cur_eval, _) =
        load_baseline_and_current(project_root, arch_path, cache_path, flags)?;
    let diff = compute_arch_diff(&resolved_ref, &base_eval, &cur_eval);
    println!("{}", format_diff(&diff, fmt_opts));
    let has_new_red = flags.strict
        && (diff
            .findings_added
            .iter()
            .any(|f| f.severity == Severity::Red)
            || diff
                .canonical_regressions
                .iter()
                .any(|r| r.severity != CanonicalSeverity::Warn));
    Ok(if has_new_red { 1 } else { 0 })
}

pub(crate) fn run_review(
    project_root: &Path,
    arch_path: &Path,
    cache_path: Option<&Path>,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let (resolved_ref, base_eval, cur_eval, test_files) =
        load_baseline_and_current(project_root, arch_path, cache_path, flags)?;
    let report = compute_review_report(&resolved_ref, &base_eval, &cur_eval, &test_files);
    println!("{}", format_review(&report, fmt_opts));
    let block = flags.strict && report.verdict == ReviewVerdict::Block;
    Ok(if block { 1 } else { 0 })
}

pub(crate) fn run_heat(
    project_root: &Path,
    analysis: &ArchitectureAnalysis,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let days = flags.days.unwrap_or(DEFAULT_HEAT_DAYS);
    let min_commits = flags.min_commits.unwrap_or(DEFAULT_MIN_SHARED_COMMITS);
    let (commits, commit_limit_reached) =
        collect_git_heat_commits(project_root, days).map_err(|e| e.to_string())?;
    let report = compute_heat_report(
        analysis,
        &commits,
        days,
        min_commits,
        flags.zone.as_deref(),
        commit_limit_reached,
    )
    .map_err(|e| e.to_string())?;
    println!("{}", format_heat(&report, fmt_opts));
    Ok(0)
}

pub(crate) fn run_hotspots(
    project_root: &Path,
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let days = flags.days.unwrap_or(DEFAULT_HEAT_DAYS);
    let limit = flags.limit.unwrap_or(DEFAULT_HOTSPOTS_LIMIT);
    let heat_report = if is_git_repo(project_root) {
        match collect_git_heat_commits(project_root, days) {
            Ok((commits, commit_limit_reached)) => Some(
                compute_heat_report(
                    analysis,
                    &commits,
                    days,
                    DEFAULT_MIN_SHARED_COMMITS,
                    None,
                    commit_limit_reached,
                )
                .map_err(|e| e.to_string())?,
            ),
            Err(_) => None,
        }
    } else {
        None
    };
    let report = compute_hotspots_report(
        analysis,
        test_files,
        heat_report.as_ref(),
        days,
        flags.zone.as_deref(),
        limit,
    )
    .map_err(|e| e.to_string())?;
    println!("{}", format_hotspots(&report, fmt_opts));
    Ok(0)
}

pub(crate) fn run_trend(
    project_root: &Path,
    arch_path: &Path,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let spec = load_arch_spec_in_root(project_root, arch_path).map_err(|e| e.to_string())?;
    let points = collect_git_trend_points(project_root, arch_path, flags.limit.unwrap_or(6))
        .map_err(|e| e.to_string())?;
    let report = build_trend_report(&spec.meta.project, points);
    println!("{}", format_trend(&report, fmt_opts));
    Ok(0)
}

pub(crate) fn run_state(
    analysis: &ArchitectureAnalysis,
    target_block: Option<&str>,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let kind_filter =
        StateKindFilter::from_str_opt(flags.kind.as_deref()).map_err(|e| e.to_string())?;
    let limit = flags.limit.unwrap_or(DEFAULT_STATE_LIMIT);
    let report = compute_state_report(
        analysis,
        target_block,
        flags.zone.as_deref(),
        kind_filter,
        flags.pure_only,
        limit,
    )
    .map_err(|e| e.to_string())?;
    println!("{}", format_state(&report, fmt_opts));
    let fail = flags.strict && report.total_pure_violations > 0;
    Ok(if fail { 1 } else { 0 })
}

pub(crate) fn run_dupes(
    project_root: &Path,
    arch_path: &Path,
    cache_path: Option<&Path>,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let cur_spec = load_arch_spec_in_root(project_root, arch_path).map_err(|e| e.to_string())?;
    let cur_snap =
        load_or_scan_project(project_root, &cur_spec, cache_path).map_err(|e| e.to_string())?;

    let mut target_files: Option<BTreeSet<String>> = None;
    let mut baseline_unchanged: Option<BTreeSet<(String, String, u64)>> = None;

    if let Some(raw_file) = flags.file.as_deref() {
        let rel = normalize_cli_target_file(project_root, raw_file)?;
        let exclude = ExcludeMatcher::new(&cur_spec).map_err(|e| e.to_string())?;
        let exists = !exclude.is_excluded(&rel)
            && cur_snap
                .files
                .iter()
                .any(|f| normalize_rel_path(&f.path) == rel);
        if !exists {
            return Err(format!(
                "Filen '{rel}' hittades inte bland skannade källfiler."
            ));
        }
        let mut set = BTreeSet::new();
        set.insert(rel);
        target_files = Some(set);
    }

    if let Some(base_ref) = flags.base.as_deref() {
        let changed = collect_git_changed_files(project_root, Some(base_ref))
            .map_err(|e| e.to_string())?;
        let git_cache_dir = if flags.root.is_none() && cache_path.is_some() {
            Some(project_root.join(".nordarch").join("git_cache"))
        } else {
            None
        };
        let (_, _, base_snap) = load_git_baseline_cached(
            project_root,
            arch_path,
            base_ref,
            git_cache_dir.as_deref(),
        )
        .map_err(|e| e.to_string())?;

        let mut base_set: BTreeSet<(String, String, u64)> = BTreeSet::new();
        for f in &base_snap.files {
            for fp in &f.functions {
                base_set.insert((f.path.clone(), qualified_fn_name(fp), fp.exact_hash));
            }
        }
        baseline_unchanged = Some(base_set);

        let changed_set: BTreeSet<String> = changed.into_iter().collect();
        target_files = match target_files {
            Some(existing) => Some(existing.intersection(&changed_set).cloned().collect()),
            None => Some(changed_set),
        };
    }

    let (threshold_pct, strict_threshold_pct) = match flags.threshold_pct {
        Some(pct) => (pct, pct),
        None => (DEFAULT_DUPE_THRESHOLD_PCT, DEFAULT_DUPE_STRICT_THRESHOLD_PCT),
    };
    let opts = DupesOptions {
        threshold_pct,
        strict_threshold_pct,
        zone_filter: flags.zone.as_deref(),
        target_files: target_files.as_ref(),
        baseline_unchanged: baseline_unchanged.as_ref(),
        limit: flags.limit.unwrap_or(DEFAULT_DUPE_LIMIT),
    };
    let report = compute_dupes_from_files(&cur_spec, &cur_snap.files, &opts)
        .map_err(|e| e.to_string())?;
    println!("{}", format_dupes(&report, fmt_opts));
    let fail = flags.strict && report.strict_matches > 0;
    Ok(if fail { 1 } else { 0 })
}

fn normalize_cli_target_file(project_root: &Path, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Flaggan --file kräver en giltig sökväg.".to_string());
    }
    let p = Path::new(trimmed);
    let rel_str = if p.is_absolute() {
        let abs_root = std::fs::canonicalize(project_root)
            .unwrap_or_else(|_| project_root.to_path_buf());
        let abs_file = std::fs::canonicalize(p)
            .map_err(|_| format!("Kunde inte hitta filen '{trimmed}'."))?;
        abs_file
            .strip_prefix(&abs_root)
            .map_err(|_| format!("Filen '{trimmed}' ligger utanför projektroten."))?
            .to_string_lossy()
            .into_owned()
    } else {
        if !is_safe_rel_path(trimmed) {
            return Err(format!("Ogiltig relativ sökväg för --file: '{trimmed}'."));
        }
        trimmed.to_string()
    };
    Ok(normalize_rel_path(&rel_str))
}
