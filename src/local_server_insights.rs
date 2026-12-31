use crate::analyzer::{
    compute_heat_report, compute_hotspots_report, compute_review_report, compute_state_report,
    evaluate_architecture_full, evaluate_architecture_with_docs, ArchitectureAnalysis,
    StateKindFilter, DEFAULT_HEAT_DAYS, DEFAULT_HOTSPOTS_LIMIT, DEFAULT_MIN_SHARED_COMMITS,
    DEFAULT_STATE_LIMIT,
};
use crate::schema::ObservedTestFile;
use crate::storage::{
    collect_git_heat_commits, is_git_repo, load_git_baseline_cached_with_canonical,
    load_or_scan_project, resolve_default_base_ref, MAX_HEAT_DAYS,
};
use std::path::Path;
use tiny_http::Request;

use super::local_server_http::{
    query_param, resolve_runtime_spec, respond_error, respond_json, UiRuntimeState,
};

pub(super) fn load_git_baseline_and_current(
    state: &UiRuntimeState,
    requested_base: Option<&str>,
) -> Result<(String, ArchitectureAnalysis, ArchitectureAnalysis, Vec<ObservedTestFile>), String> {
    let config = &state.config;
    let base_ref = match requested_base {
        Some(r) => r.to_string(),
        None => resolve_default_base_ref(&config.project_root).map_err(|e| e.to_string())?,
    };
    let git_cache_dir = if config.arch_write_enabled && config.cache_path.is_some() {
        Some(config.project_root.join(".nordarch").join("git_cache"))
    } else {
        None
    };
    let cur_spec = resolve_runtime_spec(state)?;
    let (resolved_ref, base_spec, base_snap) = load_git_baseline_cached_with_canonical(
        &config.project_root,
        &config.arch_path,
        &base_ref,
        &cur_spec.canonical_blocks,
        git_cache_dir.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    let base_eval = evaluate_architecture_with_docs(
        &base_spec,
        &base_snap.files,
        &base_snap.docs,
        false,
    )
    .map_err(|e| e.to_string())?;
    let cur_snap = load_or_scan_project(
        &config.project_root,
        &cur_spec,
        config.cache_path.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    let cur_eval =
        evaluate_architecture_with_docs(&cur_spec, &cur_snap.files, &cur_snap.docs, false)
            .map_err(|e| e.to_string())?;
    Ok((resolved_ref, base_eval, cur_eval, cur_snap.test_files))
}

fn classify_git_reason_code(project_root: &Path, reason: &str) -> &'static str {
    let lower = reason.to_ascii_lowercase();
    if lower.contains("inte i ett git-repo")
        || lower.contains("not a git repository")
        || !is_git_repo(project_root)
    {
        "no_git_repo"
    } else {
        "git_error"
    }
}

pub(super) fn handle_review_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let config = &state.config;
    let requested = query_param(raw_url, "base")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| config.default_base_ref.clone());

    if state.preview_spec.is_some() {
        let body = serde_json::json!({
            "available": false,
            "base_ref": requested,
            "reason_code": "preview_mode",
            "reason": "Förhandsvisning saknar sparad docs/arch.json för Git-granskning.",
        })
        .to_string();
        respond_json(req, 200, &body);
        return;
    }

    let review_res = load_git_baseline_and_current(state, requested.as_deref()).map(
        |(resolved_ref, base_eval, cur_eval, cur_tests)| {
            compute_review_report(&resolved_ref, &base_eval, &cur_eval, &cur_tests)
        },
    );

    let body = match review_res {
        Ok(report) => serde_json::json!({ "available": true, "report": report }).to_string(),
        Err(reason) => {
            let reason_code = classify_git_reason_code(&config.project_root, &reason);
            serde_json::json!({
                "available": false,
                "base_ref": requested,
                "reason_code": reason_code,
                "reason": reason,
            })
            .to_string()
        }
    };
    respond_json(req, 200, &body);
}

pub(super) fn handle_hotspots_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let parse_bounded = |key: &str, def: u64, max: u64| -> Result<u64, ()> {
        match query_param(raw_url, key) {
            None => Ok(def),
            Some(raw) => raw
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|v| (1..=max).contains(v))
                .ok_or(()),
        }
    };
    let Ok(days) = parse_bounded("days", DEFAULT_HEAT_DAYS as u64, MAX_HEAT_DAYS as u64) else {
        return respond_error(req, 400, "Ogiltigt 'days'-värde (kräver 1–3650).");
    };
    let Ok(limit) = parse_bounded("limit", DEFAULT_HOTSPOTS_LIMIT as u64, 500) else {
        return respond_error(req, 400, "Ogiltigt 'limit'-värde (kräver 1–500).");
    };
    let zone = query_param(raw_url, "zone")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let config = &state.config;
    let spec = match resolve_runtime_spec(state) {
        Ok(s) => s,
        Err(err) => return respond_error(req, 500, &err),
    };
    let snapshot = match load_or_scan_project(
        &config.project_root,
        &spec,
        config.cache_path.as_deref(),
    ) {
        Ok(s) => s,
        Err(err) => return respond_error(req, 500, &err.to_string()),
    };
    let analysis = match evaluate_architecture_full(
        &spec,
        &snapshot.files,
        &snapshot.docs,
        &snapshot.unindexed_docs,
        false,
    ) {
        Ok(a) => a,
        Err(err) => return respond_error(req, 500, &err.to_string()),
    };

    let heat_report = if is_git_repo(&config.project_root) {
        match collect_git_heat_commits(&config.project_root, days as u32) {
            Ok((commits, limit_hit)) => match compute_heat_report(
                &analysis,
                &commits,
                days as u32,
                DEFAULT_MIN_SHARED_COMMITS,
                None,
                limit_hit,
            ) {
                Ok(h) => Some(h),
                Err(err) => return respond_error(req, 400, &err.message),
            },
            Err(_) => None,
        }
    } else {
        None
    };

    match compute_hotspots_report(
        &analysis,
        &snapshot.test_files,
        heat_report.as_ref(),
        days as u32,
        zone.as_deref(),
        limit as usize,
    ) {
        Ok(report) => {
            let body = serde_json::json!({ "available": true, "report": report }).to_string();
            respond_json(req, 200, &body);
        }
        Err(err) => respond_error(req, 400, &err.message),
    }
}

pub(super) fn handle_state_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let kind_raw = query_param(raw_url, "kind");
    let kind_filter = match StateKindFilter::from_str_opt(kind_raw.as_deref()) {
        Ok(k) => k,
        Err(err) => return respond_error(req, 400, &err.message),
    };
    let limit = match query_param(raw_url, "limit") {
        None => DEFAULT_STATE_LIMIT,
        Some(raw) => match raw.trim().parse::<usize>().ok().filter(|v| (1..=500).contains(v)) {
            Some(v) => v,
            None => return respond_error(req, 400, "Ogiltigt 'limit'-värde (kräver 1–500)."),
        },
    };
    let pure_only = matches!(
        query_param(raw_url, "pure").as_deref().map(str::trim),
        Some("1" | "true" | "yes")
    );
    let block = query_param(raw_url, "block")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let zone = query_param(raw_url, "zone")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let config = &state.config;
    let spec = match resolve_runtime_spec(state) {
        Ok(s) => s,
        Err(err) => return respond_error(req, 500, &err),
    };
    let snapshot = match load_or_scan_project(
        &config.project_root,
        &spec,
        config.cache_path.as_deref(),
    ) {
        Ok(s) => s,
        Err(err) => return respond_error(req, 500, &err.to_string()),
    };
    let analysis = match evaluate_architecture_full(
        &spec,
        &snapshot.files,
        &snapshot.docs,
        &snapshot.unindexed_docs,
        false,
    ) {
        Ok(a) => a,
        Err(err) => return respond_error(req, 500, &err.to_string()),
    };

    match compute_state_report(
        &analysis,
        block.as_deref(),
        zone.as_deref(),
        kind_filter,
        pure_only,
        limit,
    ) {
        Ok(report) => {
            let body = serde_json::json!({ "available": true, "report": report }).to_string();
            respond_json(req, 200, &body);
        }
        Err(err) => respond_error(req, 400, &err.message),
    }
}
