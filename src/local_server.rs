use crate::analyzer::{
    attach_block_learnings, attach_block_tests, attach_solutions, compute_ui_model,
    evaluate_architecture_full,
};
use crate::schema::{is_valid_theme_name, LayoutSpec};
use crate::storage::{
    load_arch_spec_in_root, load_block_learnings, load_layout_spec, load_or_scan_project,
    load_proposals, load_user_prefs, record_recent_project, write_layout_atomic,
};
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tiny_http::{Method, Request, Server};

#[path = "local_server_http.rs"]
mod local_server_http;
#[path = "local_server_api.rs"]
mod local_server_api;
#[path = "local_server_open.rs"]
mod local_server_open;
#[path = "local_server_projects.rs"]
mod local_server_projects;

pub use local_server_http::{LocalServerError, UiServerConfig};
use local_server_http::{is_allowed_origin, read_json_body, respond_error, respond_json, respond_text};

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
const UI_EXPORT_JS: &str = include_str!("../ui/export.js");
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
    // Validera att projektet går att ladda direkt vid start och återanvänd boot-JSON på första GET /.
    let boot_json = build_ui_model_json(&config)?;
    let initial_boot = Arc::new(Mutex::new(Some(boot_json)));
    if let Some(prefs_path) = config.user_prefs_path.as_deref() {
        if let Ok(spec) = load_arch_spec_in_root(&config.project_root, &config.arch_path) {
            if let Err(err) = record_recent_project(prefs_path, &spec.meta.project, &config.project_root) {
                eprintln!("Varning: kunde inte uppdatera senaste projekt i {}: {err}", prefs_path.display());
            }
        }
    }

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
    let shared_cfg = Arc::new(RwLock::new(config));
    let mut threads = Vec::with_capacity(WORKER_THREADS);

    for _ in 0..WORKER_THREADS {
        let thread_server = Arc::clone(&server_arc);
        let thread_stop = Arc::clone(&stop);
        let thread_cfg = Arc::clone(&shared_cfg);
        let thread_boot = Arc::clone(&initial_boot);
        threads.push(thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match thread_server.recv_timeout(Duration::from_millis(250)) {
                    Ok(Some(req)) => handle_request(req, &thread_cfg, &thread_boot),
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

fn handle_request(
    req: Request,
    shared_cfg: &RwLock<UiServerConfig>,
    initial_boot: &Mutex<Option<String>>,
) {
    let raw_url = req.url().to_string();
    let path = raw_url.split('?').next().unwrap_or("/");
    let method = req.method().clone();
    if method == Method::Post && path != "/api/open" {
        if let Ok(mut guard) = initial_boot.lock() {
            *guard = None;
        }
    }
    if method == Method::Post && path == "/api/projects/switch" {
        local_server_projects::handle_project_switch_post(req, shared_cfg);
        return;
    }
    let config = match shared_cfg.read() {
        Ok(guard) => guard.clone(),
        Err(_) => {
            respond_error(req, 500, "Kunde inte läsa serverns projekttillstånd.");
            return;
        }
    };
    let config = &config;

    match (&method, path) {
        (Method::Get, "/" | "/index.html") => {
            let html = render_index_html(config, initial_boot);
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
        (Method::Get, "/export.js") => {
            respond_text(req, 200, "application/javascript; charset=utf-8", UI_EXPORT_JS);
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
        (Method::Get, "/api/projects") => {
            local_server_projects::handle_projects_get(req, config);
        }
        (Method::Get, "/api/projects/browse") => {
            local_server_projects::handle_projects_browse_get(req, &raw_url, config);
        }
        (Method::Get, "/api/trend") => {
            local_server_api::handle_trend_get(req, &raw_url, config);
        }
        (Method::Get, "/api/export.svg") => {
            local_server_api::handle_export_svg_get(req, &raw_url, config);
        }
        (Method::Post, "/api/prefs") => {
            local_server_projects::handle_prefs_post(req, config);
        }
        (Method::Post, "/api/open") => {
            local_server_open::handle_open_post(req, config);
        }
        (Method::Post, "/api/layout") => {
            if !is_allowed_origin(&req) {
                respond_error(req, 403, "Otillåten Origin-header för lokal layoutsparning.");
                return;
            }
            let Some((req, body)) = read_json_body(req) else {
                return;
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

fn render_index_html(config: &UiServerConfig, initial_boot: &Mutex<Option<String>>) -> String {
    let preloaded = initial_boot.lock().ok().and_then(|mut g| g.take());
    let boot_json = preloaded.map(Ok).unwrap_or_else(|| build_ui_model_json(config));
    let boot_tag = match boot_json {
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
    let analysis = evaluate_architecture_full(
        &spec,
        &snapshot.files,
        &snapshot.docs,
        &snapshot.unindexed_docs,
        false,
    )
    .map_err(|e| LocalServerError::new(e.to_string()))?;
    let saved_layout = match &config.layout_read_path {
        Some(path) => load_layout_spec(path).map_err(|e| LocalServerError::new(e.to_string()))?,
        None => None,
    };
    let mut model = compute_ui_model(&analysis, saved_layout.as_ref());
    attach_block_tests(&mut model, &analysis, &snapshot.test_files);
    attach_solutions(&mut model, &snapshot.solutions, &snapshot.cs_projects);
    let learnings = load_block_learnings(&config.project_root, &spec);
    attach_block_learnings(&mut model, &learnings);
    if let Some(prefs) = config
        .user_prefs_path
        .as_deref()
        .and_then(|p| load_user_prefs(p).ok())
    {
        if prefs.theme.is_some() {
            model.theme = prefs.theme;
        }
        if model.lang.is_none() && prefs.lang.is_some() {
            model.lang = prefs.lang;
        }
    }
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
        if !is_valid_theme_name(theme) {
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
