use crate::analyzer::{
    apply_allow_unused_toggle, apply_block_add, apply_block_update, apply_drift_approve_file,
    apply_drift_reject_file, apply_ignored_cycle_toggle, apply_matrix_set, apply_proposal,
    build_trend_report, compute_arch_diff, compute_block_contracts_bundle, compute_cleanup_report,
    compute_edge_detail, compute_heat_report, compute_refs_report, compute_ui_model,
    evaluate_architecture_full, evaluate_architecture_with_docs, render_ui_model_svg,
    ArchitectureAnalysis, BlockAddInput, BlockUpdateInput, MatrixSetInput, PatchResult,
    DEFAULT_HEAT_DAYS, DEFAULT_MIN_SHARED_COMMITS,
};
use crate::schema::ProposalPayload;
use crate::storage::{
    append_block_learning_md, collect_git_heat_commits, collect_git_trend_points_with_fallback_spec,
    compute_workspace_fingerprint, compute_workspace_fingerprint_for_spec, delete_proposal,
    load_git_baseline, load_layout_spec, load_or_scan_project, load_proposal,
    mutate_arch_atomic_in_root, resolve_default_base_ref, MAX_HEAT_DAYS,
};
use serde::Deserialize;
use tiny_http::Request;

use super::local_server_http::{
    is_allowed_origin, query_param, read_json_body, resolve_runtime_spec, respond_error,
    respond_json, respond_text, UiRuntimeState, UiServerConfig,
};

#[derive(Deserialize)]
struct DriftApproveBody {
    proposal_id: Option<String>,
    path: Option<String>,
    block: Option<String>,
}

#[derive(Deserialize)]
struct DriftRejectBody {
    proposal_id: Option<String>,
    path: Option<String>,
}

#[derive(Deserialize)]
struct CycleIgnoreBody {
    cycle: String,
    #[serde(default)]
    restore: bool,
}

#[derive(Deserialize)]
struct CleanupAllowBody {
    key: String,
    #[serde(default)]
    restore: bool,
}

enum ApiWriteErr {
    BadRequest(String),
    Storage(String),
}

fn load_current_analysis(state: &UiRuntimeState) -> Result<ArchitectureAnalysis, String> {
    let config = &state.config;
    let cur_spec = resolve_runtime_spec(state)?;
    let cur_snap = load_or_scan_project(
        &config.project_root,
        &cur_spec,
        config.cache_path.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    evaluate_architecture_with_docs(&cur_spec, &cur_snap.files, &cur_snap.docs, false)
        .map_err(|e| e.to_string())
}

pub(super) fn handle_contracts_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let target = query_param(raw_url, "target")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let Some(target) = target else {
        respond_error(req, 400, "Saknar query-parameter 'target'.");
        return;
    };
    let include_neighbors = query_param(raw_url, "neighbors")
        .is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes"));
    let analysis = match load_current_analysis(state) {
        Ok(a) => a,
        Err(err) => {
            respond_error(req, 500, &err);
            return;
        }
    };
    match compute_block_contracts_bundle(&analysis, &target, include_neighbors) {
        Ok(bundle) => match serde_json::to_string(&bundle) {
            Ok(json) => respond_json(req, 200, &json),
            Err(e) => respond_error(req, 500, &format!("Serialiseringsfel: {e}")),
        },
        Err(err) => respond_error(req, 404, &err.message),
    }
}

pub(super) fn handle_fingerprint_get(req: Request, state: &UiRuntimeState) {
    let config = &state.config;
    let fp_res = if let Some(spec) = &state.preview_spec {
        Ok(compute_workspace_fingerprint_for_spec(
            &config.project_root,
            spec,
            None,
            &[],
            config.layout_read_path.as_deref(),
            None,
        ))
    } else {
        compute_workspace_fingerprint(
            &config.project_root,
            &config.arch_path,
            config.layout_read_path.as_deref(),
            config.proposals_dir.as_deref(),
        )
    };
    match fp_res {
        Ok(fp) => {
            let body = serde_json::json!({
                "fingerprint": fp.fingerprint,
                "file_count": fp.file_count,
            })
            .to_string();
            respond_json(req, 200, &body);
        }
        Err(err) => respond_error(req, 500, &err.to_string()),
    }
}

pub(super) fn handle_refs_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let symbol = query_param(raw_url, "symbol")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let Some(symbol) = symbol else {
        respond_error(req, 400, "Saknar query-parameter 'symbol'.");
        return;
    };
    let block = query_param(raw_url, "block")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let query = match block {
        Some(bid) if !symbol.contains("::") => format!("{bid}::{symbol}"),
        _ => symbol,
    };
    let analysis = match load_current_analysis(state) {
        Ok(a) => a,
        Err(err) => {
            respond_error(req, 500, &err);
            return;
        }
    };
    match compute_refs_report(&analysis, &query, None) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => respond_json(req, 200, &json),
            Err(e) => respond_error(req, 500, &format!("Serialiseringsfel: {e}")),
        },
        Err(err) => respond_error(req, 404, &err.message),
    }
}

pub(super) fn handle_cleanup_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let zone = query_param(raw_url, "zone")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let block = query_param(raw_url, "block")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let analysis = match load_current_analysis(state) {
        Ok(a) => a,
        Err(err) => {
            respond_error(req, 500, &err);
            return;
        }
    };
    match compute_cleanup_report(&analysis, zone.as_deref(), block.as_deref()) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => respond_json(req, 200, &json),
            Err(e) => respond_error(req, 500, &format!("Serialiseringsfel: {e}")),
        },
        Err(err) => respond_error(req, 400, &err.message),
    }
}

pub(super) fn handle_edge_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let from = query_param(raw_url, "from")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let to = query_param(raw_url, "to")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let (Some(from), Some(to)) = (from, to) else {
        respond_error(req, 400, "Saknar query-parametrar 'from' och/eller 'to'.");
        return;
    };
    let analysis = match load_current_analysis(state) {
        Ok(a) => a,
        Err(err) => {
            respond_error(req, 500, &err);
            return;
        }
    };
    match compute_edge_detail(&analysis, &from, &to) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => respond_json(req, 200, &json),
            Err(e) => respond_error(req, 500, &format!("Serialiseringsfel: {e}")),
        },
        Err(err) => respond_error(req, 404, &err.message),
    }
}

pub(super) fn handle_heat_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let parse_bounded = |key: &str, def: u64, max: u64| -> Result<u64, ()> {
        match query_param(raw_url, key) {
            None => Ok(def),
            Some(raw) => raw.trim().parse::<u64>().ok().filter(|v| (1..=max).contains(v)).ok_or(()),
        }
    };
    let Ok(days) = parse_bounded("days", DEFAULT_HEAT_DAYS as u64, MAX_HEAT_DAYS as u64) else {
        return respond_error(req, 400, "Ogiltigt 'days'-värde (kräver 1–3650).");
    };
    let Ok(min_commits) = parse_bounded("min_commits", DEFAULT_MIN_SHARED_COMMITS as u64, 100) else {
        return respond_error(req, 400, "Ogiltigt 'min_commits'-värde (kräver 1–100).");
    };
    let zone = query_param(raw_url, "zone").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let analysis = match load_current_analysis(state) {
        Ok(a) => a,
        Err(err) => return respond_error(req, 500, &err),
    };
    let commits = match collect_git_heat_commits(&state.config.project_root, days as u32) {
        Ok(c) => c,
        Err(err) => {
            let body = serde_json::json!({ "available": false, "days": days, "reason_code": "no_git_repo", "reason": err.to_string() }).to_string();
            return respond_json(req, 200, &body);
        }
    };
    match compute_heat_report(&analysis, &commits, days as u32, min_commits as usize, zone.as_deref()) {
        Ok(report) => {
            let body = serde_json::json!({ "available": true, "report": report }).to_string();
            respond_json(req, 200, &body);
        }
        Err(err) => respond_error(req, 400, &err.message),
    }
}

pub(super) fn handle_diff_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let config = &state.config;
    let requested = query_param(raw_url, "base")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| config.default_base_ref.clone());

    if state.preview_spec.is_some() {
        let body = serde_json::json!({
            "available": false,
            "base_ref": requested,
            "reason": "Förhandsvisning saknar sparad docs/arch.json för Git-diff.",
        })
        .to_string();
        respond_json(req, 200, &body);
        return;
    }

    let diff_res = (|| -> Result<_, String> {
        let base_ref = match requested.clone() {
            Some(r) => r,
            None => resolve_default_base_ref(&config.project_root).map_err(|e| e.to_string())?,
        };
        let (resolved_ref, base_spec, base_snap) =
            load_git_baseline(&config.project_root, &config.arch_path, &base_ref)
                .map_err(|e| e.to_string())?;
        let base_eval = evaluate_architecture_with_docs(
            &base_spec,
            &base_snap.files,
            &base_snap.docs,
            false,
        )
        .map_err(|e| e.to_string())?;
        let cur_eval = load_current_analysis(state)?;
        Ok(compute_arch_diff(&resolved_ref, &base_eval, &cur_eval))
    })();

    let body = match diff_res {
        Ok(diff) => serde_json::json!({ "available": true, "diff": diff }).to_string(),
        Err(reason) => serde_json::json!({
            "available": false,
            "base_ref": requested,
            "reason": reason,
        })
        .to_string(),
    };
    respond_json(req, 200, &body);
}

pub(super) fn handle_write_post(req: Request, path: &str, config: &UiServerConfig) {
    let Some((req, body)) = guard_and_read_body(req, config) else {
        return;
    };

    let outcome: Result<PatchResult, ApiWriteErr> = match path {
        "/api/block" => handle_block_add(&body, config),
        "/api/block/update" => handle_block_update(&body, config),
        "/api/matrix" => handle_matrix_set(&body, config),
        "/api/cycle/ignore" => handle_cycle_ignore(&body, config),
        "/api/cleanup/allow" => handle_cleanup_allow(&body, config),
        "/api/drift/approve" => handle_drift_approve(&body, config),
        "/api/drift/reject" => handle_drift_reject(&body, config),
        _ => {
            respond_error(req, 404, "Okänd skrivresurs.");
            return;
        }
    };

    match outcome {
        Ok(res) => match serde_json::to_string(&res) {
            Ok(json) => respond_json(req, 200, &json),
            Err(e) => respond_error(req, 500, &format!("Serialiseringsfel: {e}")),
        },
        Err(ApiWriteErr::BadRequest(msg)) => respond_error(req, 400, &msg),
        Err(ApiWriteErr::Storage(msg)) => respond_error(req, 500, &msg),
    }
}

fn guard_and_read_body(req: Request, config: &UiServerConfig) -> Option<(Request, Vec<u8>)> {
    if !is_allowed_origin(&req) {
        respond_error(req, 403, "Otillåten Origin-header för lokal skrivning.");
        return None;
    }
    if !config.arch_write_enabled {
        let body = serde_json::json!({
            "error": "Skrivskyddat läge (--root): skrivande åtgärder är inaktiverade.",
            "read_only": true,
        })
        .to_string();
        respond_json(req, 403, &body);
        return None;
    }
    read_json_body(req)
}

pub(super) fn handle_trend_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let config = &state.config;
    let limit = query_param(raw_url, "limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(6);
    let spec = match resolve_runtime_spec(state) {
        Ok(s) => s,
        Err(err) => {
            respond_error(req, 500, &err);
            return;
        }
    };
    let points = match collect_git_trend_points_with_fallback_spec(
        &config.project_root,
        &config.arch_path,
        state.preview_spec.as_ref(),
        limit,
    ) {
        Ok(p) => p,
        Err(err) => {
            respond_error(req, 400, &err.to_string());
            return;
        }
    };
    let report = build_trend_report(&spec.meta.project, points);
    match serde_json::to_string(&report) {
        Ok(json) => respond_json(req, 200, &json),
        Err(err) => respond_error(req, 500, &format!("Kunde inte serialisera trend: {err}")),
    }
}

pub(super) fn handle_export_svg_get(req: Request, raw_url: &str, state: &UiRuntimeState) {
    let config = &state.config;
    let theme = query_param(raw_url, "theme").unwrap_or_else(|| "dark".to_string());
    let hide_detours = query_param(raw_url, "hide_detours")
        .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let spec = match resolve_runtime_spec(state) {
        Ok(s) => s,
        Err(err) => {
            respond_error(req, 500, &err);
            return;
        }
    };
    let snapshot = match load_or_scan_project(&config.project_root, &spec, config.cache_path.as_deref()) {
        Ok(s) => s,
        Err(err) => {
            respond_error(req, 500, &err.to_string());
            return;
        }
    };
    let analysis = match evaluate_architecture_full(
        &spec,
        &snapshot.files,
        &snapshot.docs,
        &snapshot.unindexed_docs,
        false,
    ) {
        Ok(a) => a,
        Err(err) => {
            respond_error(req, 500, &err.to_string());
            return;
        }
    };
    let saved_layout = match config.layout_read_path.as_deref() {
        Some(path) => match load_layout_spec(path) {
            Ok(layout) => layout,
            Err(err) => {
                respond_error(req, 500, &err.to_string());
                return;
            }
        },
        None => None,
    };
    let model = compute_ui_model(&analysis, saved_layout.as_ref());
    let svg = render_ui_model_svg(&model, &theme, hide_detours);
    respond_text(req, 200, "image/svg+xml; charset=utf-8", &svg);
}

fn handle_block_add(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: BlockAddInput = parse_json(body)?;
    mutate_with_validation(config, |spec| apply_block_add(spec, &input))
}

fn handle_block_update(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: BlockUpdateInput = parse_json(body)?;
    mutate_with_validation(config, |spec| apply_block_update(spec, &input))
}

fn handle_matrix_set(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: MatrixSetInput = parse_json(body)?;
    mutate_with_validation(config, |spec| apply_matrix_set(spec, &input))
}

fn handle_cycle_ignore(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: CycleIgnoreBody = parse_json(body)?;
    mutate_with_validation(config, |spec| apply_ignored_cycle_toggle(spec, &input.cycle, !input.restore))
}

fn handle_cleanup_allow(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: CleanupAllowBody = parse_json(body)?;
    mutate_with_validation(config, |spec| apply_allow_unused_toggle(spec, &input.key, !input.restore))
}

fn handle_drift_approve(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: DriftApproveBody = parse_json(body)?;
    if let Some(prop_id) = input.proposal_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let dir = config
            .proposals_dir
            .as_deref()
            .ok_or_else(|| ApiWriteErr::BadRequest("Förslagsmapp är inte konfigurerad.".to_string()))?;
        let proposal = load_proposal(dir, prop_id).map_err(|e| ApiWriteErr::BadRequest(e.to_string()))?;
        let res = mutate_with_validation(config, |spec| apply_proposal(spec, &proposal))?;
        if let ProposalPayload::LearningAdd {
            block,
            rule,
            doc_path,
        } = &proposal.payload
        {
            append_block_learning_md(&config.project_root, block, rule, doc_path.as_deref())
                .map_err(|e| ApiWriteErr::Storage(e.to_string()))?;
        }
        delete_proposal(dir, prop_id).map_err(|e| ApiWriteErr::Storage(e.to_string()))?;
        return Ok(res);
    }
    let path = input
        .path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiWriteErr::BadRequest("Ange path+block eller proposal_id.".to_string()))?;
    let block = input
        .block
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiWriteErr::BadRequest("Ange block för att mappa driftfil.".to_string()))?;
    mutate_with_validation(config, |spec| apply_drift_approve_file(spec, path, block))
}

fn handle_drift_reject(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: DriftRejectBody = parse_json(body)?;
    if let Some(prop_id) = input.proposal_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let dir = config
            .proposals_dir
            .as_deref()
            .ok_or_else(|| ApiWriteErr::BadRequest("Förslagsmapp är inte konfigurerad.".to_string()))?;
        delete_proposal(dir, prop_id).map_err(|e| ApiWriteErr::BadRequest(e.to_string()))?;
        return Ok(PatchResult {
            action: "proposal_reject".to_string(),
            target: prop_id.to_string(),
            detail: "deleted".to_string(),
            changed: true,
        });
    }
    let path = input
        .path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiWriteErr::BadRequest("Ange path eller proposal_id.".to_string()))?;
    mutate_with_validation(config, |spec| apply_drift_reject_file(spec, path))
}

fn parse_json<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, ApiWriteErr> {
    serde_json::from_slice(bytes).map_err(|e| ApiWriteErr::BadRequest(format!("Ogiltig JSON: {e}")))
}

fn mutate_with_validation<F>(
    config: &UiServerConfig,
    patcher: F,
) -> Result<PatchResult, ApiWriteErr>
where
    F: FnOnce(&crate::schema::ArchSpec) -> Result<(crate::schema::ArchSpec, PatchResult), crate::analyzer::AnalyzerError>,
{
    let mut validation_err: Option<String> = None;
    let res = mutate_arch_atomic_in_root(&config.project_root, &config.arch_path, |spec| {
        match patcher(spec) {
            Ok(ok) => Ok(ok),
            Err(err) => {
                validation_err = Some(err.to_string());
                Err(err.to_string())
            }
        }
    });
    match res {
        Ok(patch_res) => Ok(patch_res),
        Err(storage_err) => {
            if let Some(msg) = validation_err {
                Err(ApiWriteErr::BadRequest(msg))
            } else {
                Err(ApiWriteErr::Storage(storage_err.to_string()))
            }
        }
    }
}
