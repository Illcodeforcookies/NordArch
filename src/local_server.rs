use crate::analyzer::{
    attach_block_learnings, attach_block_tests, attach_flow_perf, attach_solutions,
    compute_flow_report, compute_ui_model, evaluate_architecture_full,
};
use crate::schema::{is_valid_theme_name, locale_json, Lang, LayoutSpec};
use crate::storage::{
    load_arch_spec_in_root, load_block_learnings, load_layout_spec, load_or_scan_project,
    load_perf_report, load_proposals, load_user_prefs, record_recent_project, write_layout_atomic,
};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tiny_http::{Method, Request, Server};

#[path = "local_server_http.rs"]
mod local_server_http;
#[path = "local_server_api.rs"]
mod local_server_api;
#[path = "local_server_insights.rs"]
mod local_server_insights;
#[path = "local_server_write.rs"]
mod local_server_write;
#[path = "local_server_open.rs"]
mod local_server_open;
#[path = "local_server_projects.rs"]
mod local_server_projects;
#[path = "local_server_setup.rs"]
mod local_server_setup;
#[path = "local_server_browser.rs"]
mod local_server_browser;
#[path = "local_server_v2.rs"]
mod local_server_v2;

pub use local_server_http::{LocalServerError, UiServerConfig};
use local_server_http::{
    build_initial_runtime_state, is_allowed_origin, read_json_body, resolve_runtime_spec,
    respond_error, respond_json, respond_text, UiRuntimeState,
};

const WORKER_THREADS: usize = 4;

const UI_INDEX_HTML: &str = include_str!("../ui/index.html");
const STATIC_ASSETS: &[(&str, &str, &str)] = &[
    ("/favicon.svg", "image/svg+xml", include_str!("../ui/favicon.svg")),
    ("/styles.css", "text/css; charset=utf-8", include_str!("../ui/styles.css")),
    ("/app.js", "application/javascript; charset=utf-8", include_str!("../ui/app.js")),
    ("/app_events.js", "application/javascript; charset=utf-8", include_str!("../ui/app_events.js")),
    ("/canvas.js", "application/javascript; charset=utf-8", include_str!("../ui/canvas.js")),
    ("/canvas_draw.js", "application/javascript; charset=utf-8", include_str!("../ui/canvas_draw.js")),
    ("/canvas_edges.js", "application/javascript; charset=utf-8", include_str!("../ui/canvas_edges.js")),
    ("/canvas_whatif.js", "application/javascript; charset=utf-8", include_str!("../ui/canvas_whatif.js")),
    ("/canvas_theme.js", "application/javascript; charset=utf-8", include_str!("../ui/canvas_theme.js")),
    ("/panel.js", "application/javascript; charset=utf-8", include_str!("../ui/panel.js")),
    ("/panel_overview.js", "application/javascript; charset=utf-8", include_str!("../ui/panel_overview.js")),
    ("/contracts.js", "application/javascript; charset=utf-8", include_str!("../ui/contracts.js")),
    ("/cleanup.js", "application/javascript; charset=utf-8", include_str!("../ui/cleanup.js")),
    ("/edge_inspector.js", "application/javascript; charset=utf-8", include_str!("../ui/edge_inspector.js")),
    ("/heat.js", "application/javascript; charset=utf-8", include_str!("../ui/heat.js")),
    ("/canvas_heat.js", "application/javascript; charset=utf-8", include_str!("../ui/canvas_heat.js")),
    ("/review.js", "application/javascript; charset=utf-8", include_str!("../ui/review.js")),
    ("/hotspots.js", "application/javascript; charset=utf-8", include_str!("../ui/hotspots.js")),
    ("/state.js", "application/javascript; charset=utf-8", include_str!("../ui/state.js")),
    ("/styles_panels.css", "text/css; charset=utf-8", include_str!("../ui/styles_panels.css")),
    ("/styles_v2.css", "text/css; charset=utf-8", include_str!("../ui/styles_v2.css")),
    ("/portfolio.js", "application/javascript; charset=utf-8", include_str!("../ui/portfolio.js")),
    ("/canvas_flows.js", "application/javascript; charset=utf-8", include_str!("../ui/canvas_flows.js")),
    ("/v2_panels.js", "application/javascript; charset=utf-8", include_str!("../ui/v2_panels.js")),
    ("/v2_panels_next.js", "application/javascript; charset=utf-8", include_str!("../ui/v2_panels_next.js")),
    ("/prompt.js", "application/javascript; charset=utf-8", include_str!("../ui/prompt.js")),
    ("/i18n.js", "application/javascript; charset=utf-8", include_str!("../ui/i18n.js")),
    ("/lenses.js", "application/javascript; charset=utf-8", include_str!("../ui/lenses.js")),
    ("/spotlight.js", "application/javascript; charset=utf-8", include_str!("../ui/spotlight.js")),
    ("/actions.js", "application/javascript; charset=utf-8", include_str!("../ui/actions.js")),
    ("/export.js", "application/javascript; charset=utf-8", include_str!("../ui/export.js")),
    ("/live.js", "application/javascript; charset=utf-8", include_str!("../ui/live.js")),
    ("/panel_views.js", "application/javascript; charset=utf-8", include_str!("../ui/panel_views.js")),
    ("/prefs.js", "application/javascript; charset=utf-8", include_str!("../ui/prefs.js")),
    ("/project_modal.js", "application/javascript; charset=utf-8", include_str!("../ui/project_modal.js")),
];

pub struct UiServerHandle {
    port: u16,
    stop: Arc<AtomicBool>,
    server: Arc<Server>,
    threads: Vec<JoinHandle<()>>,
    bye_at: Arc<Mutex<Option<Instant>>>,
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
    start_ui_server_with_opts(config, false, false)
}

fn start_ui_server_with_opts(
    config: UiServerConfig,
    prompt_browser_setup: bool,
    desktop_app: bool,
) -> Result<UiServerHandle, LocalServerError> {
    let runtime = build_initial_runtime_state(config, prompt_browser_setup, desktop_app);
    // Validera att projektet går att ladda direkt vid start och återanvänd boot-JSON på första GET /.
    let boot_json = build_ui_model_json(&runtime)?;
    let initial_boot = Arc::new(Mutex::new(Some(boot_json)));
    if runtime.preview_spec.is_none() {
        if let Some(prefs_path) = runtime.config.user_prefs_path.as_deref() {
            if let Ok(spec) =
                load_arch_spec_in_root(&runtime.config.project_root, &runtime.config.arch_path)
            {
                if let Err(err) =
                    record_recent_project(prefs_path, &spec.meta.project, &runtime.config.project_root)
                {
                    eprintln!(
                        "Varning: kunde inte uppdatera senaste projekt i {}: {err}",
                        prefs_path.display()
                    );
                }
            }
        }
    }

    let port = runtime.config.port;
    let addr = ("127.0.0.1", port);
    let server = Server::http(addr)
        .map_err(|e| LocalServerError::new(format!("Kunde inte binda 127.0.0.1:{port}: {e}")))?;
    let bound_port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .ok_or_else(|| LocalServerError::new("Kunde inte läsa bunden lokal port."))?;

    let server_arc = Arc::new(server);
    let stop = Arc::new(AtomicBool::new(false));
    let shared_state = Arc::new(RwLock::new(runtime));
    let bye_at = Arc::new(Mutex::new(None));
    let mut threads = Vec::with_capacity(WORKER_THREADS);

    for _ in 0..WORKER_THREADS {
        let thread_server = Arc::clone(&server_arc);
        let thread_stop = Arc::clone(&stop);
        let thread_state = Arc::clone(&shared_state);
        let thread_boot = Arc::clone(&initial_boot);
        let thread_bye = Arc::clone(&bye_at);
        threads.push(thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match thread_server.recv_timeout(Duration::from_millis(250)) {
                    Ok(Some(req)) => {
                        handle_request(req, &thread_state, &thread_boot, &thread_bye)
                    }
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
        bye_at,
    })
}

pub fn serve_ui(config: UiServerConfig, open_browser: bool) -> Result<(), LocalServerError> {
    serve_ui_desktop(config, open_browser, false)
}

pub fn serve_ui_desktop(
    config: UiServerConfig,
    open_browser: bool,
    desktop_app: bool,
) -> Result<(), LocalServerError> {
    let preferred_browser = config
        .user_prefs_path
        .as_deref()
        .and_then(|p| load_user_prefs(p).ok())
        .and_then(|prefs| prefs.browser);
    let handle = start_ui_server_with_opts(config, open_browser, desktop_app)?;
    let url = handle.url();
    if !desktop_app {
        println!("NordArch UI: {url}");
        let _ = std::io::stdout().flush();
    }

    if open_browser {
        if let Err(err) = local_server_browser::launch_browser(&url, preferred_browser.as_deref()) {
            eprintln!("Varning: {err}. Öppna {url} manuellt i webbläsaren.");
        }
    }

    loop {
        thread::sleep(Duration::from_millis(250));
        if desktop_app {
            let should_exit = handle
                .bye_at
                .lock()
                .ok()
                .and_then(|g| *g)
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(3));
            if should_exit {
                handle.shutdown();
                break;
            }
        }
    }
    Ok(())
}

fn handle_request(
    req: Request,
    shared_state: &RwLock<UiRuntimeState>,
    initial_boot: &Mutex<Option<String>>,
    bye_at: &Mutex<Option<Instant>>,
) {
    let raw_url = req.url().to_string();
    let path = raw_url.split('?').next().unwrap_or("/");
    let method = req.method().clone();
    if path == "/api/bye" && method == Method::Post {
        if !is_allowed_origin(&req) {
            respond_error(req, 403, "Otillåten Origin-header.");
            return;
        }
        if let Ok(mut guard) = bye_at.lock() {
            *guard = Some(Instant::now());
        }
        respond_json(req, 200, r#"{"ok":true}"#);
        return;
    }
    if let Ok(mut guard) = bye_at.lock() {
        *guard = None;
    }
    if method == Method::Post && path != "/api/open" {
        if let Ok(mut guard) = initial_boot.lock() {
            *guard = None;
        }
    }
    if method == Method::Post && path == "/api/projects/switch" {
        local_server_projects::handle_project_switch_post(req, shared_state);
        return;
    }
    if method == Method::Post && path == "/api/projects/setup" {
        local_server_setup::handle_project_setup_post(req, shared_state);
        return;
    }
    let state = match shared_state.read() {
        Ok(guard) => guard.clone(),
        Err(_) => {
            respond_error(req, 500, "Kunde inte läsa serverns projekttillstånd.");
            return;
        }
    };
    let state = &state;
    let config = &state.config;

    if method == Method::Get {
        if let Some((_, mime, content)) = STATIC_ASSETS.iter().find(|(p, _, _)| *p == path) {
            respond_text(req, 200, mime, content);
            return;
        }
    }

    match (&method, path) {
        (Method::Get, "/" | "/index.html") => {
            let html = render_index_html(state, initial_boot);
            respond_text(req, 200, "text/html; charset=utf-8", &html);
        }
        (Method::Get, "/locales/sv.json") => {
            respond_text(req, 200, "application/json; charset=utf-8", locale_json(Lang::Sv));
        }
        (Method::Get, "/locales/en.json") => {
            respond_text(req, 200, "application/json; charset=utf-8", locale_json(Lang::En));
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
        (Method::Get, "/api/model") => match build_ui_model_json(state) {
            Ok(json) => respond_json(req, 200, &json),
            Err(err) => respond_error(req, 500, &err.message),
        },
        (Method::Get, "/api/diff") => {
            local_server_api::handle_diff_get(req, &raw_url, state);
        }
        (Method::Get, "/api/review") => {
            local_server_insights::handle_review_get(req, &raw_url, state);
        }
        (Method::Get, "/api/contracts") => {
            local_server_api::handle_contracts_get(req, &raw_url, state);
        }
        (Method::Get, "/api/fingerprint") => {
            local_server_api::handle_fingerprint_get(req, state);
        }
        (Method::Get, "/api/refs") => {
            local_server_api::handle_refs_get(req, &raw_url, state);
        }
        (Method::Get, "/api/cleanup") => {
            local_server_api::handle_cleanup_get(req, &raw_url, state);
        }
        (Method::Get, "/api/edge") => {
            local_server_api::handle_edge_get(req, &raw_url, state);
        }
        (Method::Get, "/api/heat") => {
            local_server_api::handle_heat_get(req, &raw_url, state);
        }
        (Method::Get, "/api/hotspots") => {
            local_server_insights::handle_hotspots_get(req, &raw_url, state);
        }
        (Method::Get, "/api/state") => {
            local_server_insights::handle_state_get(req, &raw_url, state);
        }
        (Method::Get, "/api/projects") => {
            local_server_projects::handle_projects_get(req, state);
        }
        (Method::Get, "/api/projects/browse") => {
            local_server_projects::handle_projects_browse_get(req, &raw_url, config);
        }
        (Method::Get, "/api/projects/setup") => {
            local_server_setup::handle_project_setup_get(req, &raw_url, state);
        }
        (Method::Get, "/api/trend") => local_server_api::handle_trend_get(req, &raw_url, state),
        (Method::Get, "/api/export.svg") => local_server_api::handle_export_svg_get(req, &raw_url, state),
        (Method::Get, "/api/portfolio") => local_server_v2::handle_portfolio_get(req, state),
        (Method::Get, "/api/mission") => local_server_v2::handle_mission_get(req, state),
        (Method::Post, "/api/mission") => local_server_v2::handle_mission_post(req, state),
        (Method::Post, "/api/mission/clear") | (Method::Delete, "/api/mission") => {
            local_server_v2::handle_mission_clear(req, state);
        }
        (Method::Get, "/api/plan") => local_server_v2::handle_plan_get(req, &raw_url, state),
        (Method::Post, "/api/whatif") => local_server_v2::handle_whatif_post(req, state),
        (Method::Get, "/api/split") => local_server_v2::handle_split_get(req, &raw_url, state),
        (Method::Get, "/api/dataflow") => local_server_v2::handle_dataflow_get(req, state),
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
            | "/api/cycle/ignore"
            | "/api/cleanup/allow"
            | "/api/exclude"
            | "/api/drift/approve"
            | "/api/drift/reject",
        ) => {
            local_server_write::handle_write_post(req, path, config);
        }
        _ => respond_error(req, 404, "Okänd resurs."),
    }
}

fn render_index_html(state: &UiRuntimeState, initial_boot: &Mutex<Option<String>>) -> String {
    let preloaded = initial_boot.lock().ok().and_then(|mut g| g.take());
    let boot_json = preloaded.map(Ok).unwrap_or_else(|| build_ui_model_json(state));
    let boot_tag = match boot_json {
        Ok(json) => {
            let safe_json = json.replace("</", r"<\/");
            format!(r#"<script id="nordarch-boot" type="application/json">{safe_json}</script>"#)
        }
        Err(_) => String::new(),
    };
    let locales_raw = format!(
        r#"{{"sv":{},"en":{}}}"#,
        locale_json(Lang::Sv),
        locale_json(Lang::En)
    );
    let safe_locales = locales_raw.replace("</", r"<\/");
    let locales_tag =
        format!(r#"<script id="nordarch-locales" type="application/json">{safe_locales}</script>"#);
    UI_INDEX_HTML.replace("<!--NORDARCH_BOOT-->", &format!("{locales_tag}\n  {boot_tag}"))
}

fn build_ui_model_json(state: &UiRuntimeState) -> Result<String, LocalServerError> {
    let config = &state.config;
    let spec = resolve_runtime_spec(state).map_err(LocalServerError::new)?;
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
    let mut val = serde_json::to_value(&model)
        .map_err(|e| LocalServerError::new(format!("Kunde inte serialisera UI-modell: {e}")))?;
    match load_perf_report(&config.project_root) {
        Ok(Some(perf)) => {
            if let Ok(mut flow_rep) = compute_flow_report(&analysis, None) {
                attach_flow_perf(&mut flow_rep, &perf);
                if let Ok(flows_val) = serde_json::to_value(&flow_rep.flows) {
                    val["flows"] = flows_val;
                }
            }
        }
        Ok(None) => {}
        Err(err) => eprintln!("Varning: kunde inte läsa .nordarch/perf.json: {err}"),
    }
    serde_json::to_string(&val)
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
