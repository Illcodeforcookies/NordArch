use crate::analyzer::{compute_review_report, evaluate_architecture_with_docs};
use crate::storage::{is_git_repo, load_git_baseline, load_or_scan_project, resolve_default_base_ref};
use std::path::Path;
use tiny_http::Request;

use super::local_server_http::{
    query_param, resolve_runtime_spec, respond_json, UiRuntimeState,
};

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

    let review_res = (|| -> Result<_, String> {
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
        let cur_spec = resolve_runtime_spec(state)?;
        let cur_snap = load_or_scan_project(
            &config.project_root,
            &cur_spec,
            config.cache_path.as_deref(),
        )
        .map_err(|e| e.to_string())?;
        let cur_eval =
            evaluate_architecture_with_docs(&cur_spec, &cur_snap.files, &cur_snap.docs, false)
                .map_err(|e| e.to_string())?;
        Ok(compute_review_report(
            &resolved_ref,
            &base_eval,
            &cur_eval,
            &cur_snap.test_files,
        ))
    })();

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
