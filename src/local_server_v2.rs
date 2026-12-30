use super::local_server_http::{
    is_allowed_origin, query_param, read_json_body, resolve_runtime_spec, respond_error,
    respond_json, UiRuntimeState,
};
use super::local_server_insights::load_git_baseline_and_current;
use super::local_server_projects::collect_known_projects;
use crate::analyzer::{
    compute_block_split, compute_dataflow_report, compute_remediation_plan_lang,
    compute_review_report, evaluate_architecture_full, evaluate_mission_check,
    simulate_whatif_lang, ArchitectureAnalysis, WhatIfOp,
};
use crate::schema::{slugify_mission_id, tr, Lang, MissionSpec, ObservedTestFile};
use crate::storage::{
    clear_mission_file, collect_git_changed_files, collect_portfolio_report, is_git_repo,
    load_mission_spec, load_or_scan_project, write_mission_atomic,
};
use serde::Deserialize;
use tiny_http::Request;

#[derive(Deserialize)]
struct MissionPostBody {
    #[serde(default)]
    id: Option<String>,
    title: String,
    #[serde(default)]
    allowed_blocks: Vec<String>,
    #[serde(default)]
    allowed_paths: Vec<String>,
    #[serde(default = "default_true")]
    forbid_breaking_contracts: bool,
    #[serde(default = "default_true")]
    forbid_new_red: bool,
    #[serde(default)]
    forbid_new_edges_out: bool,
    #[serde(default)]
    base_ref: Option<String>,
}

fn default_true() -> bool {
    true
}

fn load_current_analysis(
    state: &UiRuntimeState,
) -> Result<(ArchitectureAnalysis, Vec<ObservedTestFile>), String> {
    let config = &state.config;
    let spec = resolve_runtime_spec(state)?;
    let snapshot = load_or_scan_project(
        &config.project_root,
        &spec,
        config.cache_path.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    let analysis = evaluate_architecture_full(
        &spec,
        &snapshot.files,
        &snapshot.docs,
        &snapshot.unindexed_docs,
        false,
    )
    .map_err(|e| e.to_string())?;
    Ok((analysis, snapshot.test_files))
}

pub(super) fn handle_portfolio_get(req: Request, state: &UiRuntimeState) {
    let (current_root, projects) = collect_known_projects(state);
    let report = collect_portfolio_report(&current_root, &projects);
    match serde_json::to_string(&report) {
        Ok(json) => respond_json(req, 200, &json),
        Err(err) => respond_error(req, 500, &format!("Kunde inte serialisera portfölj: {err}")),
    }
}

pub(super) fn handle_mission_get(req: Request, state: &UiRuntimeState) {
    let config = &state.config;
    let read_only = !config.arch_write_enabled;
    let mission = match load_mission_spec(&config.project_root) {
        Ok(m) => m,
        Err(err) => return respond_error(req, 500, &err.to_string()),
    };
    let Some(mission_spec) = mission else {
        let body = serde_json::json!({
            "active": false,
            "read_only": read_only,
            "mission": null,
            "check": null,
        })
        .to_string();
        respond_json(req, 200, &body);
        return;
    };

    let (analysis, _) = match load_current_analysis(state) {
        Ok(v) => v,
        Err(err) => return respond_error(req, 500, &err),
    };
    let changed = if is_git_repo(&config.project_root) {
        collect_git_changed_files(&config.project_root, mission_spec.base_ref.as_deref())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let review = if state.preview_spec.is_none() && is_git_repo(&config.project_root) {
        load_git_baseline_and_current(state, mission_spec.base_ref.as_deref())
            .ok()
            .map(|(resolved_ref, base_eval, cur_eval, cur_tests)| {
                compute_review_report(&resolved_ref, &base_eval, &cur_eval, &cur_tests)
            })
    } else {
        None
    };
    let check = evaluate_mission_check(&mission_spec, &analysis, &changed, review.as_ref());
    let body = serde_json::json!({
        "active": true,
        "read_only": read_only,
        "mission": mission_spec,
        "check": check,
    })
    .to_string();
    respond_json(req, 200, &body);
}

fn parse_lang_param(raw_url: &str) -> Lang {
    query_param(raw_url, "lang")
        .and_then(|raw| Lang::from_code(&raw))
        .unwrap_or(Lang::En)
}

pub(super) fn handle_mission_post(req: Request, state: &UiRuntimeState) {
    if !is_allowed_origin(&req) {
        return respond_error(req, 403, &tr(Lang::En, "err.bad_origin", &[]));
    }
    if !state.config.arch_write_enabled {
        return respond_error(req, 403, &tr(Lang::En, "err.readonly_mission", &[]));
    }
    let Some((req, bytes)) = read_json_body(req) else {
        return;
    };
    let body: MissionPostBody = match serde_json::from_slice(&bytes) {
        Ok(b) => b,
        Err(err) => return respond_error(req, 400, &format!("Ogiltig uppdrags-JSON: {err}")),
    };
    let id = body
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| slugify_mission_id(&body.title));
    let spec = MissionSpec {
        schema_version: 1,
        id,
        title: body.title,
        allowed_blocks: body.allowed_blocks,
        allowed_paths: body.allowed_paths,
        forbid_breaking_contracts: body.forbid_breaking_contracts,
        forbid_new_red: body.forbid_new_red,
        forbid_new_edges_out: body.forbid_new_edges_out,
        base_ref: body
            .base_ref
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    };
    if let Err(err) = spec.validate() {
        return respond_error(req, 400, &err.to_string());
    }
    let norm = spec.normalized();
    if let Err(err) = write_mission_atomic(&state.config.project_root, &norm) {
        return respond_error(req, 500, &err.to_string());
    }
    let resp = serde_json::json!({ "saved": true, "mission": norm }).to_string();
    respond_json(req, 200, &resp);
}

pub(super) fn handle_mission_clear(req: Request, state: &UiRuntimeState) {
    if !is_allowed_origin(&req) {
        return respond_error(req, 403, &tr(Lang::En, "err.bad_origin", &[]));
    }
    if !state.config.arch_write_enabled {
        return respond_error(req, 403, &tr(Lang::En, "err.readonly_mission", &[]));
    }
    match clear_mission_file(&state.config.project_root) {
        Ok(cleared) => respond_json(req, 200, &serde_json::json!({ "cleared": cleared }).to_string()),
        Err(err) => respond_error(req, 500, &err.to_string()),
    }
}

pub(super) fn handle_plan_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let lang = parse_lang_param(raw_url);
    let limit = match query_param(raw_url, "limit") {
        None => 5usize,
        Some(raw) => match raw.trim().parse::<usize>().ok().filter(|v| (1..=100).contains(v)) {
            Some(v) => v,
            None => return respond_error(req, 400, &tr(lang, "err.invalid_limit", &[])),
        },
    };
    let (analysis, _) = match load_current_analysis(state) {
        Ok(v) => v,
        Err(err) => return respond_error(req, 500, &err),
    };
    let report = compute_remediation_plan_lang(&analysis, limit, lang);
    match serde_json::to_string(&report) {
        Ok(json) => respond_json(req, 200, &json),
        Err(err) => respond_error(req, 500, &format!("Failed to serialize remediation plan: {err}")),
    }
}

pub(super) fn handle_whatif_post(req: Request, state: &UiRuntimeState) {
    let lang = parse_lang_param(req.url());
    if !is_allowed_origin(&req) {
        return respond_error(req, 403, &tr(lang, "err.bad_origin", &[]));
    }
    let Some((req, bytes)) = read_json_body(req) else {
        return;
    };
    let op: WhatIfOp = match serde_json::from_slice(&bytes) {
        Ok(o) => o,
        Err(err) => return respond_error(req, 400, &format!("Invalid whatif JSON: {err}")),
    };
    let (analysis, test_files) = match load_current_analysis(state) {
        Ok(v) => v,
        Err(err) => return respond_error(req, 500, &err),
    };
    match simulate_whatif_lang(&analysis, &test_files, &op, lang) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => respond_json(req, 200, &json),
            Err(err) => respond_error(req, 500, &format!("Failed to serialize whatif: {err}")),
        },
        Err(err) => respond_error(req, 400, &err.message),
    }
}

pub(super) fn handle_split_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let lang = parse_lang_param(raw_url);
    let Some(block_id) = query_param(raw_url, "block")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    else {
        return respond_error(req, 400, &tr(lang, "err.missing_block_param", &[]));
    };
    let groups = match query_param(raw_url, "groups") {
        None => 2usize,
        Some(raw) => match raw.trim().parse::<usize>().ok().filter(|v| (2..=4).contains(v)) {
            Some(v) => v,
            None => return respond_error(req, 400, &tr(lang, "err.invalid_groups", &[])),
        },
    };
    let (analysis, _) = match load_current_analysis(state) {
        Ok(v) => v,
        Err(err) => return respond_error(req, 500, &err),
    };
    match compute_block_split(&analysis, &block_id, groups) {
        Ok(mut report) => {
            if let Some(key) = &report.reason_key {
                let pairs: Vec<(&str, &str)> = report
                    .reason_args
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                report.reason = Some(tr(lang, key, &pairs));
            }
            match serde_json::to_string(&report) {
                Ok(json) => respond_json(req, 200, &json),
                Err(err) => respond_error(req, 500, &format!("Failed to serialize split: {err}")),
            }
        }
        Err(err) => respond_error(req, 400, &err.message),
    }
}

pub(super) fn handle_dataflow_get(req: Request, state: &UiRuntimeState) {
    let (analysis, _) = match load_current_analysis(state) {
        Ok(v) => v,
        Err(err) => return respond_error(req, 500, &err),
    };
    let report = compute_dataflow_report(&analysis);
    match serde_json::to_string(&report) {
        Ok(json) => respond_json(req, 200, &json),
        Err(err) => respond_error(req, 500, &format!("Kunde inte serialisera dataflöde: {err}")),
    }
}
