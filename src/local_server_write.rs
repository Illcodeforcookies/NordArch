use crate::analyzer::{
    apply_allow_unused_toggle, apply_block_add, apply_block_update, apply_drift_approve_file,
    apply_drift_reject_file, apply_exclude_path_toggle, apply_ignored_cycle_toggle,
    apply_matrix_set, apply_proposal, BlockAddInput, BlockUpdateInput, MatrixSetInput, PatchResult,
};
use crate::schema::ProposalPayload;
use crate::storage::{
    append_block_learning_md, delete_proposal, load_proposal, mutate_arch_atomic_in_root,
};
use serde::Deserialize;
use tiny_http::Request;

use super::local_server_http::{
    is_allowed_origin, read_json_body, respond_error, respond_json, UiServerConfig,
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

#[derive(Deserialize)]
struct ExcludePathBody {
    pattern: String,
    #[serde(default)]
    remove: bool,
}

enum ApiWriteErr {
    BadRequest(String),
    Storage(String),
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
        "/api/exclude" => handle_exclude(&body, config),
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
    mutate_with_validation(config, |spec| {
        apply_ignored_cycle_toggle(spec, &input.cycle, !input.restore)
    })
}

fn handle_cleanup_allow(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: CleanupAllowBody = parse_json(body)?;
    mutate_with_validation(config, |spec| {
        apply_allow_unused_toggle(spec, &input.key, !input.restore)
    })
}

fn handle_exclude(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: ExcludePathBody = parse_json(body)?;
    mutate_with_validation(config, |spec| {
        apply_exclude_path_toggle(spec, &input.pattern, !input.remove)
    })
}

fn handle_drift_approve(body: &[u8], config: &UiServerConfig) -> Result<PatchResult, ApiWriteErr> {
    let input: DriftApproveBody = parse_json(body)?;
    if let Some(prop_id) = input
        .proposal_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let dir = config.proposals_dir.as_deref().ok_or_else(|| {
            ApiWriteErr::BadRequest("Förslagsmapp är inte konfigurerad.".to_string())
        })?;
        let proposal =
            load_proposal(dir, prop_id).map_err(|e| ApiWriteErr::BadRequest(e.to_string()))?;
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
    if let Some(prop_id) = input
        .proposal_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let dir = config.proposals_dir.as_deref().ok_or_else(|| {
            ApiWriteErr::BadRequest("Förslagsmapp är inte konfigurerad.".to_string())
        })?;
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
    F: FnOnce(
        &crate::schema::ArchSpec,
    ) -> Result<(crate::schema::ArchSpec, PatchResult), crate::analyzer::AnalyzerError>,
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
