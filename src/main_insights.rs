use nordarch::agent_format::{
    format_diff, format_heat, format_hotspots, format_review, format_state, format_trend,
    FormatOptions,
};
use nordarch::analyzer::{
    build_trend_report, compute_arch_diff, compute_heat_report, compute_hotspots_report,
    compute_review_report, compute_state_report, evaluate_architecture_with_docs,
    ArchitectureAnalysis, ReviewVerdict, StateKindFilter, DEFAULT_HEAT_DAYS,
    DEFAULT_HOTSPOTS_LIMIT, DEFAULT_MIN_SHARED_COMMITS, DEFAULT_STATE_LIMIT,
};
use crate::main_args::CliFlags;
use nordarch::schema::{ObservedTestFile, Severity};
use nordarch::storage::{
    collect_git_heat_commits, collect_git_trend_points, is_git_repo, load_arch_spec_in_root,
    load_git_baseline_cached, load_or_scan_project, resolve_default_base_ref,
};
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
    let (resolved_ref, base_spec, base_snap) = load_git_baseline_cached(
        project_root,
        arch_path,
        &base_ref,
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
    let cur_spec = load_arch_spec_in_root(project_root, arch_path).map_err(|e| e.to_string())?;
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
        && diff
            .findings_added
            .iter()
            .any(|f| f.severity == Severity::Red);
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
