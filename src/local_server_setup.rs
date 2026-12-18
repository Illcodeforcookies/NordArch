use super::local_server_http::{
    is_allowed_origin, query_param, read_json_body, respond_error, respond_json, UiRuntimeState,
};
use crate::analyzer::{plan_project_setup, SetupPlan};
use crate::storage::{
    apply_setup_plan, discover_init_inputs, inspect_setup_state, record_recent_project,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use tiny_http::Request;

#[derive(Deserialize, Default)]
struct ProjectSetupBody {
    lang: Option<String>,
}

fn parse_lang_sv(raw: Option<&str>) -> bool {
    !matches!(raw.map(str::trim), Some("en") | Some("EN"))
}

fn build_setup_plan_for_preview(
    project_root: &Path,
    arch_path: &Path,
    sv: bool,
) -> Result<SetupPlan, String> {
    let discovery = discover_init_inputs(project_root, None).map_err(|e| e.to_string())?;
    let existing = inspect_setup_state(project_root, arch_path).map_err(|e| e.to_string())?;
    Ok(plan_project_setup(&discovery, &existing, sv, false))
}

fn validate_setup_eligible(state: &UiRuntimeState) -> Result<(PathBuf, PathBuf, Option<PathBuf>), (u16, &'static str)> {
    if !state.base_writable {
        return Err((
            403,
            "Skrivskyddat läge (--root): skrivande åtgärder är inaktiverade.",
        ));
    }
    if state.preview_spec.is_none() || state.open_picker_on_load {
        return Err((400, "Projektet har redan en aktiv docs/arch.json."));
    }
    Ok((
        state.config.project_root.clone(),
        state.config.arch_path.clone(),
        state.config.user_prefs_path.clone(),
    ))
}

pub(super) fn handle_project_setup_get(
    req: Request,
    raw_url: &str,
    state: &UiRuntimeState,
) {
    if !is_allowed_origin(&req) {
        respond_error(req, 403, "Otillåten Origin-header för projektaktivering.");
        return;
    }
    let (project_root, arch_path, _) = match validate_setup_eligible(state) {
        Ok(paths) => paths,
        Err((code, msg)) => {
            respond_error(req, code, msg);
            return;
        }
    };
    let sv = parse_lang_sv(query_param(raw_url, "lang").as_deref());
    let plan = match build_setup_plan_for_preview(&project_root, &arch_path, sv) {
        Ok(p) => p,
        Err(msg) => {
            respond_error(req, 500, &msg);
            return;
        }
    };
    let actions: Vec<serde_json::Value> = plan
        .actions
        .iter()
        .map(|a| {
            serde_json::json!({
                "path": a.path,
                "status": a.status,
                "description": a.description,
            })
        })
        .collect();
    let body = serde_json::json!({
        "project": plan.project,
        "root": project_root.to_string_lossy(),
        "zones": plan.arch_spec.zones.len(),
        "blocks": plan.arch_spec.blocks.len(),
        "docs": plan.arch_spec.docs.len(),
        "actions": actions,
    })
    .to_string();
    respond_json(req, 200, &body);
}

pub(super) fn handle_project_setup_post(req: Request, shared_state: &RwLock<UiRuntimeState>) {
    if !is_allowed_origin(&req) {
        respond_error(req, 403, "Otillåten Origin-header för projektaktivering.");
        return;
    }
    let Some((req, bytes)) = read_json_body(req) else {
        return;
    };
    let body: ProjectSetupBody = if bytes.iter().any(|b| !b.is_ascii_whitespace()) {
        match serde_json::from_slice(&bytes) {
            Ok(b) => b,
            Err(e) => {
                respond_error(req, 400, &format!("Ogiltig projektaktiverings-JSON: {e}"));
                return;
            }
        }
    } else {
        ProjectSetupBody::default()
    };

    let (project_root, arch_path, prefs_path) = {
        let Ok(guard) = shared_state.read() else {
            respond_error(req, 500, "Kunde inte läsa serverns projekttillstånd.");
            return;
        };
        match validate_setup_eligible(&guard) {
            Ok(paths) => paths,
            Err((code, msg)) => {
                respond_error(req, code, msg);
                return;
            }
        }
    };

    let sv = parse_lang_sv(body.lang.as_deref());
    let plan = match build_setup_plan_for_preview(&project_root, &arch_path, sv) {
        Ok(p) => p,
        Err(msg) => {
            respond_error(req, 500, &msg);
            return;
        }
    };
    let written = match apply_setup_plan(&project_root, &arch_path, &plan) {
        Ok(files) => files,
        Err(e) => {
            respond_error(req, 500, &e.to_string());
            return;
        }
    };

    {
        let Ok(mut guard) = shared_state.write() else {
            respond_error(req, 500, "Kunde inte uppdatera serverns projekttillstånd.");
            return;
        };
        if guard.config.project_root != project_root {
            respond_error(
                req,
                409,
                "Projektet byttes under aktiveringen; ladda om kartan.",
            );
            return;
        }
        let layout_file = project_root.join("docs").join("arch.layout.json");
        guard.preview_spec = None;
        guard.open_picker_on_load = false;
        guard.config.arch_write_enabled = true;
        guard.config.layout_read_path = Some(layout_file.clone());
        guard.config.layout_write_path = Some(layout_file);
        guard.config.cache_path = Some(project_root.join(".nordarch").join("observed.json"));
        guard.config.proposals_dir = Some(project_root.join(".nordarch").join("proposals"));
    }

    if let Some(pp) = prefs_path.as_deref() {
        if let Err(err) = record_recent_project(pp, &plan.project, &project_root) {
            eprintln!(
                "Varning: kunde inte spara aktiverat projekt i {}: {err}",
                pp.display()
            );
        }
    }

    let resp = serde_json::json!({
        "activated": true,
        "project": plan.project,
        "root": project_root.to_string_lossy(),
        "written": written,
    })
    .to_string();
    respond_json(req, 200, &resp);
}
