use crate::analyzer::{compute_ui_model, evaluate_architecture_with_docs};
use crate::schema::LayoutSpec;
use crate::storage::{
    load_arch_spec_in_root, load_layout_spec, load_or_scan_project, load_proposals,
    write_layout_atomic,
};
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tiny_http::{Method, Request, Server};

#[path = "local_server_http.rs"]
mod local_server_http;
#[path = "local_server_api.rs"]
mod local_server_api;
#[path = "local_server_open.rs"]
mod local_server_open;

pub use local_server_http::{LocalServerError, UiServerConfig};
use local_server_http::{
    is_allowed_origin, read_limited_body, respond_error, respond_json, respond_text,
    MAX_LAYOUT_BODY_BYTES,
};

const WORKER_THREADS: usize = 4;

const UI_INDEX_HTML: &str = include_str!("../ui/index.html");
const UI_STYLES_CSS: &str = include_str!("../ui/styles.css");
const UI_APP_JS: &str = include_str!("../ui/app.js");
const UI_CANVAS_JS: &str = include_str!("../ui/canvas.js");
const UI_CANVAS_DRAW_JS: &str = include_str!("../ui/canvas_draw.js");
const UI_CANVAS_THEME_JS: &str = include_str!("../ui/canvas_theme.js");
const UI_PANEL_JS: &str = include_str!("../ui/panel.js");
const UI_PANEL_VIEWS_JS: &str = include_str!("../ui/panel_views.js");
const UI_PREFS_JS: &str = include_str!("../ui/prefs.js");
const UI_CONTRACTS_JS: &str = include_str!("../ui/contracts.js");
const UI_PROMPT_JS: &str = include_str!("../ui/prompt.js");
const UI_I18N_JS: &str = include_str!("../ui/i18n.js");
const UI_I18N_LENSES_JS: &str = include_str!("../ui/i18n_lenses.js");
const UI_LENSES_JS: &str = include_str!("../ui/lenses.js");
const UI_SPOTLIGHT_JS: &str = include_str!("../ui/spotlight.js");
const UI_ACTIONS_JS: &str = include_str!("../ui/actions.js");
const UI_LIVE_JS: &str = include_str!("../ui/live.js");

pub struct UiServerHandle {
    port: u16,
    stop: Arc<AtomicBool>,
    server: Arc<Server>,
    threads: Vec<JoinHandle<()>>,
}

impl UiServerHandle {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn shutdown(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for _ in 0..self.threads.len().max(WORKER_THREADS) {
            self.server.unblock();
        }
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for UiServerHandle {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

pub fn start_ui_server(config: UiServerConfig) -> Result<UiServerHandle, LocalServerError> {
    // Validera att projektet går att ladda direkt vid start så fel ger snabb återkoppling.
    let _ = build_ui_model_json(&config)?;

    let addr = ("127.0.0.1", config.port);
    let server = Server::http(addr)
        .map_err(|e| LocalServerError::new(format!("Kunde inte binda 127.0.0.1:{}: {e}", config.port)))?;
    let bound_port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .ok_or_else(|| LocalServerError::new("Kunde inte läsa bunden lokal port."))?;

    let server_arc = Arc::new(server);
    let stop = Arc::new(AtomicBool::new(false));
    let shared_cfg = Arc::new(config);
    let mut threads = Vec::with_capacity(WORKER_THREADS);

    for _ in 0..WORKER_THREADS {
        let thread_server = Arc::clone(&server_arc);
        let thread_stop = Arc::clone(&stop);
        let thread_cfg = Arc::clone(&shared_cfg);
        threads.push(thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match thread_server.recv_timeout(Duration::from_millis(250)) {
                    Ok(Some(req)) => handle_request(req, &thread_cfg),
                    Ok(None) => {}
                    Err(_) => break,
                }
            }
        }));
    }

    Ok(UiServerHandle {
        port: bound_port,
        stop,
        server: server_arc,
        threads,
    })
}

pub fn serve_ui(config: UiServerConfig, open_browser: bool) -> Result<(), LocalServerError> {
    let handle = start_ui_server(config)?;
    let url = handle.url();
    println!("NordArch UI: {url}");
    let _ = std::io::stdout().flush();

    if open_browser {
        if let Err(err) = launch_edge_app(&url) {
            eprintln!("Varning: {err}. Öppna {url} manuellt i webbläsaren.");
        }
    }

    loop {
        thread::sleep(Duration::from_millis(250));
    }
}

fn handle_request(mut req: Request, config: &UiServerConfig) {
    let raw_url = req.url().to_string();
    let path = raw_url.split('?').next().unwrap_or("/");
    let method = req.method().clone();

    match (&method, path) {
        (Method::Get, "/" | "/index.html") => {
            let html = render_index_html(config);
            respond_text(req, 200, "text/html; charset=utf-8", &html);
        }
        (Method::Get, "/styles.css") => {
            respond_text(req, 200, "text/css; charset=utf-8", UI_STYLES_CSS);
        }
        (Method::Get, "/app.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_APP_JS);
        }
        (Method::Get, "/canvas.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_CANVAS_JS);
        }
        (Method::Get, "/canvas_draw.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_CANVAS_DRAW_JS);
        }
        (Method::Get, "/canvas_theme.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_CANVAS_THEME_JS);
        }
        (Method::Get, "/panel.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_PANEL_JS);
        }
        (Method::Get, "/contracts.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_CONTRACTS_JS);
        }
        (Method::Get, "/prompt.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_PROMPT_JS);
        }
        (Method::Get, "/i18n.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_I18N_JS);
        }
        (Method::Get, "/i18n_lenses.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_I18N_LENSES_JS);
        }
        (Method::Get, "/lenses.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_LENSES_JS);
        }
        (Method::Get, "/spotlight.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_SPOTLIGHT_JS);
        }
        (Method::Get, "/actions.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_ACTIONS_JS);
        }
        (Method::Get, "/live.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_LIVE_JS);
        }
        (Method::Get, "/panel_views.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_PANEL_VIEWS_JS);
        }
        (Method::Get, "/prefs.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_PREFS_JS);
        }
        (Method::Get, "/api/health") => {
            let body = serde_json::json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "read_only": !config.arch_write_enabled,
            })
            .to_string();
            respond_json(req, 200, &body);
        }
        (Method::Get, "/api/model") => match build_ui_model_json(config) {
            Ok(json) => respond_json(req, 200, &json),
            Err(err) => respond_error(req, 500, &err.message),
        },
        (Method::Get, "/api/diff") => {
            local_server_api::handle_diff_get(req, &raw_url, config);
        }
        (Method::Get, "/api/contracts") => {
            local_server_api::handle_contracts_get(req, &raw_url, config);
        }
        (Method::Get, "/api/fingerprint") => {
            local_server_api::handle_fingerprint_get(req, config);
        }
        (Method::Get, "/api/refs") => {
            local_server_api::handle_refs_get(req, &raw_url, config);
        }
        (Method::Post, "/api/open") => {
            local_server_open::handle_open_post(req, config);
        }
        (Method::Post, "/api/layout") => {
            if !is_allowed_origin(&req) {
                respond_error(req, 403, "Otillåten Origin-header för lokal layoutsparning.");
                return;
            }
            if let Some(len) = req.body_length() {
                if len > MAX_LAYOUT_BODY_BYTES {
                    respond_error(req, 413, "Layout-JSON överstiger maxgränsen (256 KB).");
                    return;
                }
            }
            let body = match read_limited_body(&mut req, MAX_LAYOUT_BODY_BYTES) {
                Ok(b) => b,
                Err(code) => {
                    respond_error(
                        req,
                        code,
                        if code == 413 {
                            "Layout-JSON överstiger maxgränsen (256 KB)."
                        } else {
                            "Kunde inte läsa request-body."
                        },
                    );
                    return;
                }
            };
            let layout: LayoutSpec = match parse_and_validate_layout(&body) {
                Ok(l) => l,
                Err(msg) => {
                    respond_error(req, 400, &msg);
                    return;
                }
            };
            let Some(write_path) = &config.layout_write_path else {
                respond_json(req, 200, r#"{"saved":false,"read_only":true}"#);
                return;
            };
            match write_layout_atomic(write_path, &layout) {
                Ok(()) => respond_json(req, 200, r#"{"saved":true,"read_only":false}"#),
                Err(err) => respond_error(req, 500, &err.to_string()),
            }
        }
        (Method::Post, "/api/layout/reset") => {
            if !is_allowed_origin(&req) {
                respond_error(req, 403, "Otillåten Origin-header för layoutåterställning.");
                return;
            }
            let Some(write_path) = &config.layout_write_path else {
                respond_json(req, 200, r#"{"reset":false,"read_only":true}"#);
                return;
            };
            if write_path.exists() {
                if let Err(err) = std::fs::remove_file(write_path) {
                    respond_error(req, 500, &format!("Kunde inte ta bort layoutfil: {err}"));
                    return;
                }
            }
            respond_json(req, 200, r#"{"reset":true,"read_only":false}"#);
        }
        (
            Method::Post,
            "/api/block"
            | "/api/block/update"
            | "/api/matrix"
            | "/api/drift/approve"
            | "/api/drift/reject",
        ) => {
            local_server_api::handle_write_post(req, path, config);
        }
        _ => respond_error(req, 404, "Okänd resurs."),
    }
}

fn render_index_html(config: &UiServerConfig) -> String {
    let boot_tag = match build_ui_model_json(config) {
        Ok(json) => {
            let safe_json = json.replace("</", r"<\/");
            format!(r#"<script id="nordarch-boot" type="application/json">{safe_json}</script>"#)
        }
        Err(_) => String::new(),
    };
    UI_INDEX_HTML.replace("<!--NORDARCH_BOOT-->", &boot_tag)
}

fn build_ui_model_json(config: &UiServerConfig) -> Result<String, LocalServerError> {
    let spec = load_arch_spec_in_root(&config.project_root, &config.arch_path)
        .map_err(|e| LocalServerError::new(e.to_string()))?;
    let snapshot = load_or_scan_project(&config.project_root, &spec, config.cache_path.as_deref())
        .map_err(|e| LocalServerError::new(e.to_string()))?;
    let analysis =
        evaluate_architecture_with_docs(&spec, &snapshot.files, &snapshot.docs, false)
            .map_err(|e| LocalServerError::new(e.to_string()))?;
    let saved_layout = match &config.layout_read_path {
        Some(path) => load_layout_spec(path).map_err(|e| LocalServerError::new(e.to_string()))?,
        None => None,
    };
    let mut model = compute_ui_model(&analysis, saved_layout.as_ref());
    model.read_only = !config.arch_write_enabled;
    model.git_base_ref = config.default_base_ref.clone();
    if let Some(dir) = &config.proposals_dir {
        model.proposals = load_proposals(dir).map_err(|e| LocalServerError::new(e.to_string()))?;
    }
    serde_json::to_string(&model)
        .map_err(|e| LocalServerError::new(format!("Kunde inte serialisera UI-modell: {e}")))
}

fn parse_and_validate_layout(bytes: &[u8]) -> Result<LayoutSpec, String> {
    let layout: LayoutSpec =
        serde_json::from_slice(bytes).map_err(|e| format!("Ogiltig layout-JSON: {e}"))?;
    if layout.schema_version != 1 {
        return Err("schema_version måste vara 1.".to_string());
    }
    if let Some(lang) = &layout.lang {
        if lang != "sv" && lang != "en" {
            return Err(format!("Ogiltigt språk i layout-JSON: '{lang}'."));
        }
    }
    if let Some(theme) = &layout.theme {
        if !matches!(
            theme.as_str(),
            "default" | "dark" | "high_contrast" | "colorblind"
        ) {
            return Err(format!("Ogiltigt tema i layout-JSON: '{theme}'."));
        }
    }
    if layout.zones.len() > 256 {
        return Err("För många zoner i layout-JSON.".to_string());
    }
    for (zone_id, pos) in &layout.zones {
        if zone_id.trim().is_empty() || !pos.x.is_finite() || !pos.y.is_finite() {
            return Err(format!("Ogiltiga koordinater för zon '{zone_id}'."));
        }
    }
    Ok(layout)
}

fn launch_edge_app(url: &str) -> Result<(), String> {
    let app_arg = format!("--app={url}");
    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        "msedge.exe",
    ];
    for candidate in candidates {
        if candidate.contains('\\') && !Path::new(candidate).exists() {
            continue;
        }
        if Command::new(candidate)
            .args([&app_arg, "--window-size=1440,860"])
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }
    Err("Hittade inte msedge.exe".to_string())
}
