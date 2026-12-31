use crate::analyzer::generate_initial_arch;
use crate::schema::{ArchSpec, MetaSpec, RulesSpec, UnmappedFileMode, ZoneSpec};
use crate::storage::{discover_init_inputs, load_arch_spec_in_root, load_user_prefs};
use std::fmt;
use std::io::Read;
use std::path::PathBuf;
use tiny_http::{Header, Request, Response, StatusCode};

pub(super) const MAX_LAYOUT_BODY_BYTES: usize = 262_144;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalServerError {
    pub message: String,
}

impl LocalServerError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for LocalServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for LocalServerError {}

#[derive(Debug, Clone)]
pub struct UiServerConfig {
    pub project_root: PathBuf,
    pub arch_path: PathBuf,
    pub cache_path: Option<PathBuf>,
    pub layout_read_path: Option<PathBuf>,
    pub layout_write_path: Option<PathBuf>,
    pub proposals_dir: Option<PathBuf>,
    pub user_prefs_path: Option<PathBuf>,
    pub arch_write_enabled: bool,
    pub default_base_ref: Option<String>,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub(super) struct UiRuntimeState {
    pub config: UiServerConfig,
    pub base_writable: bool,
    pub preview_spec: Option<ArchSpec>,
    pub prompt_browser_setup: bool,
    pub desktop_app: bool,
    pub open_picker_on_load: bool,
}

pub(super) fn resolve_runtime_spec(state: &UiRuntimeState) -> Result<ArchSpec, String> {
    if let Some(spec) = &state.preview_spec {
        return Ok(spec.clone());
    }
    load_arch_spec_in_root(&state.config.project_root, &state.config.arch_path)
        .map_err(|e| e.to_string())
}

pub(super) fn build_welcome_spec() -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        meta: MetaSpec {
            project: "NordArch".to_string(),
            languages: vec!["rust".to_string()],
            roots: vec![".nordarch_welcome_empty".to_string()],
            exclude_paths: Vec::new(),
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: Vec::new(),
            rejected_paths: Vec::new(),
            allow_duplicate_symbols: Vec::new(),
            allow_duplicate_pairs: Vec::new(),
            allow_unused: Vec::new(),
            ignored_cycles: Vec::new(),
            sql_allowed_tags: Vec::new(),
            forbid_pure_implicit_state: false,
        },
        includes: Vec::new(),
        zones: vec![ZoneSpec {
            id: "welcome".to_string(),
            name: "Välj projekt".to_string(),
            layer: 0,
            allowed_deps: Vec::new(),
            display: None,
        }],
        blocks: Vec::new(),
        flows: Vec::new(),
        matrices: Vec::new(),
        docs: Vec::new(),
        canonical_blocks: Vec::new(),
    }
}

pub(super) fn build_initial_runtime_state(
    mut config: UiServerConfig,
    prompt_browser_setup: bool,
    desktop_app: bool,
) -> UiRuntimeState {
    let base_writable = config.arch_write_enabled;
    let mut preview_spec: Option<ArchSpec> = None;
    let mut open_picker_on_load = false;

    if !config.arch_path.is_file() {
        if let Ok(discovery) = discover_init_inputs(&config.project_root, None) {
            if !discovery.languages.is_empty() {
                preview_spec = Some(generate_initial_arch(&discovery, true));
                config.arch_write_enabled = false;
                config.layout_write_path = None;
                config.cache_path = None;
                config.proposals_dir = None;
            }
        }
        let mut loaded_recent = false;
        if preview_spec.is_none() && base_writable {
            if let Some(recent) = config
                .user_prefs_path
                .as_deref()
                .and_then(|p| load_user_prefs(p).ok())
                .and_then(|prefs| {
                    prefs.recent_projects.into_iter().find(|r| {
                        let p = PathBuf::from(&r.root);
                        p.join("docs").join("arch.json").is_file()
                    })
                })
            {
                let root = PathBuf::from(&recent.root);
                let layout = root.join("docs").join("arch.layout.json");
                config.project_root = root.clone();
                config.arch_path = root.join("docs").join("arch.json");
                config.cache_path = Some(root.join(".nordarch").join("observed.json"));
                config.layout_read_path = Some(layout.clone());
                config.layout_write_path = Some(layout);
                config.proposals_dir = Some(root.join(".nordarch").join("proposals"));
                loaded_recent = true;
            }
        }
        if preview_spec.is_none() && !loaded_recent && (desktop_app || prompt_browser_setup) {
            preview_spec = Some(build_welcome_spec());
            open_picker_on_load = true;
            config.arch_write_enabled = false;
            config.layout_write_path = None;
            config.cache_path = None;
            config.proposals_dir = None;
        }
    }

    UiRuntimeState {
        config,
        base_writable,
        preview_spec,
        prompt_browser_setup,
        desktop_app,
        open_picker_on_load,
    }
}

pub(super) fn query_param(raw_url: &str, key: &str) -> Option<String> {
    let query = raw_url.split_once('?')?.1;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(decode_pct(v));
        }
    }
    None
}

fn decode_pct(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(super) fn is_allowed_origin(req: &Request) -> bool {
    let Some(origin_hdr) = req
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case("origin"))
    else {
        return true;
    };
    let val = origin_hdr.value.as_str().trim();
    if val == "http://127.0.0.1" || val == "http://localhost" {
        return true;
    }
    let port_str = val
        .strip_prefix("http://127.0.0.1:")
        .or_else(|| val.strip_prefix("http://localhost:"));
    matches!(port_str, Some(p) if !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn read_limited_body(req: &mut Request, limit: usize) -> Result<Vec<u8>, u16> {
    let mut buf = Vec::new();
    req.as_reader()
        .take((limit + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| 400u16)?;
    if buf.len() > limit {
        return Err(413);
    }
    Ok(buf)
}

pub(super) fn read_json_body(mut req: Request) -> Option<(Request, Vec<u8>)> {
    if let Some(len) = req.body_length() {
        if len > MAX_LAYOUT_BODY_BYTES {
            respond_error(req, 413, "Request-body överstiger maxgränsen (256 KB).");
            return None;
        }
    }
    match read_limited_body(&mut req, MAX_LAYOUT_BODY_BYTES) {
        Ok(bytes) => Some((req, bytes)),
        Err(code) => {
            respond_error(
                req,
                code,
                if code == 413 {
                    "Request-body överstiger maxgränsen (256 KB)."
                } else {
                    "Kunde inte läsa request-body."
                },
            );
            None
        }
    }
}

pub(super) fn respond_text(req: Request, status: u16, content_type: &str, body: &str) {
    let mut resp = Response::from_string(body).with_status_code(StatusCode(status));
    if let Ok(h) = Header::from_bytes("Content-Type", content_type) {
        resp.add_header(h);
    }
    if let Ok(h) = Header::from_bytes("Cache-Control", "no-store") {
        resp.add_header(h);
    }
    let _ = req.respond(resp);
}

pub(super) fn respond_json(req: Request, status: u16, json_body: &str) {
    respond_text(req, status, "application/json; charset=utf-8", json_body);
}

pub(super) fn respond_error(req: Request, status: u16, message: &str) {
    let body = serde_json::json!({ "error": message }).to_string();
    respond_json(req, status, &body);
}
