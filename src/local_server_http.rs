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
