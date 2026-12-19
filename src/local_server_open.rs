use super::local_server_http::{
    is_allowed_origin, read_limited_body, respond_error, respond_json, UiServerConfig,
};
use crate::schema::{is_safe_rel_path, normalize_rel_path};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use tiny_http::Request;

const MAX_OPEN_BODY_BYTES: usize = 16_384;

#[derive(Deserialize)]
struct OpenRequestBody {
    path: String,
    line: Option<usize>,
    dry_run: Option<bool>,
}

pub(super) fn handle_open_post(mut req: Request, config: &UiServerConfig) {
    if !is_allowed_origin(&req) {
        respond_error(req, 403, "Otillåten Origin-header för lokal filöppning.");
        return;
    }
    let body = match read_limited_body(&mut req, MAX_OPEN_BODY_BYTES) {
        Ok(b) => b,
        Err(code) => {
            respond_error(req, code, "Ogiltig request-body för filöppning.");
            return;
        }
    };
    let parsed: OpenRequestBody = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            respond_error(req, 400, &format!("Ogiltig JSON: {e}"));
            return;
        }
    };

    let raw_path = parsed.path.trim();
    if !is_safe_rel_path(raw_path) {
        respond_error(
            req,
            400,
            "Ogiltig relativ filsökväg: traversal utanför projektroten nekas.",
        );
        return;
    }
    let rel = normalize_rel_path(raw_path);
    let mut joined = config.project_root.clone();
    for seg in rel.split('/') {
        joined.push(seg);
    }

    let Ok(canon_root) = std::fs::canonicalize(&config.project_root) else {
        respond_error(req, 500, "Kunde inte lösa projektrot.");
        return;
    };
    if !joined.is_file() {
        respond_error(req, 404, &format!("Filen finns inte: {rel}"));
        return;
    }
    let Ok(canon_target) = std::fs::canonicalize(&joined) else {
        respond_error(req, 404, &format!("Kunde inte läsa fil: {rel}"));
        return;
    };
    if !canon_target.starts_with(&canon_root) {
        respond_error(req, 403, "Sökvägen pekar utanför projektroten.");
        return;
    }

    let line = parsed.line.unwrap_or(1).max(1);
    let location = format!("{rel}:{line}");
    let uri = build_vscode_uri(&canon_target, line);

    let uri_only = parsed.dry_run.unwrap_or(false)
        || std::env::var("NORDARCH_OPEN_MODE").as_deref() == Ok("uri");
    let launched = if uri_only {
        false
    } else {
        try_launch_editor(&canon_target, line)
    };

    let payload = serde_json::json!({
        "ok": true,
        "location": location,
        "uri": uri,
        "launched": launched,
    })
    .to_string();
    respond_json(req, 200, &payload);
}

fn build_vscode_uri(abs_path: &Path, line: usize) -> String {
    let mut s = abs_path.to_string_lossy().replace('\\', "/");
    if let Some(stripped) = s.strip_prefix("//?/") {
        s = stripped.to_string();
    }
    if !s.starts_with('/') {
        s = format!("/{s}");
    }
    format!("vscode://file{s}:{line}")
}

fn try_launch_editor(abs_path: &Path, line: usize) -> bool {
    let mut target_str = abs_path.to_string_lossy().to_string();
    if let Some(stripped) = target_str.strip_prefix(r"\\?\") {
        target_str = stripped.to_string();
    }
    let goto_arg = format!("{target_str}:{line}");
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(custom) = std::env::var("NORDARCH_EDITOR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            candidates.push(PathBuf::from(trimmed));
        }
    }
    candidates.push(PathBuf::from("code.cmd"));
    candidates.push(PathBuf::from("code"));

    for bin in candidates {
        if Command::new(&bin).args(["--goto", &goto_arg]).spawn().is_ok() {
            return true;
        }
    }
    false
}
