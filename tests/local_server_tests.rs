mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::schema::{BlockStatus, ProposalPayload, ProposalSpec};
use nordarch::storage::{load_arch_spec, write_proposal_atomic};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

fn setup_test_project() -> TempDirGuard {
    let repo = TempDirGuard::new("local_server");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "ServerTest", "languages": ["python"], "roots": ["src"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": []
          },
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "app",  "name": "App",   "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Modell", "paths": ["src/model.py"] },
            { "id": "cli",   "zone": "app",  "status": "active", "tags": ["io"],   "summary": "CLI",    "paths": ["src/cli.py"] }
          ],
          "docs": [
            { "id": "guide", "path": "docs/GUIDE.md", "title": "Serverguide", "summary": "Lokal webbserver", "blocks": ["cli"], "tags": ["ui"] }
          ]
        }"#,
    );
    write_utf8(&root.join("src/model.py"), "x = 1\n");
    write_utf8(&root.join("src/cli.py"), "import model\n");
    write_utf8(&root.join("docs/GUIDE.md"), "# Serverguide\n\n## Endpoints\n");
    repo
}

struct HttpResp {
    status: u16,
    headers: BTreeMap<String, String>,
    body: String,
}

fn http_request(
    port: u16,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: &str,
) -> HttpResp {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in extra_headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split_pos = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP header separator");
    let head = String::from_utf8_lossy(&raw[..split_pos]);
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let body_str = String::from_utf8(raw[split_pos + 4..].to_vec()).expect("UTF-8 response");
    HttpResp {
        status,
        headers,
        body: body_str,
    }
}

#[test]
fn local_server_serves_assets_model_and_saves_layout_atomically() {
    let repo = setup_test_project();
    let root = repo.path();
    let layout_path = root.join("docs").join("arch.layout.json");
    let cache_dir = TempDirGuard::new("server_cache");

    let handle = start_ui_server(UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path: root.join("docs").join("arch.json"),
        cache_path: Some(cache_dir.path().join("observed.json")),
        layout_read_path: Some(layout_path.clone()),
        layout_write_path: Some(layout_path.clone()),
        proposals_dir: Some(root.join(".nordarch").join("proposals")),
        user_prefs_path: None,
        arch_write_enabled: true,
        default_base_ref: None,
        port: 0,
    })
    .expect("start_ui_server");
    let port = handle.port();

    for (path, mime_sub) in [
        ("/", "text/html"),
        ("/styles.css", "text/css"),
        ("/app.js", "javascript"),
        ("/canvas.js", "javascript"),
        ("/canvas_draw.js", "javascript"),
        ("/canvas_theme.js", "javascript"),
        ("/panel.js", "javascript"),
        ("/contracts.js", "javascript"),
        ("/prompt.js", "javascript"),
        ("/i18n.js", "javascript"),
        ("/locales/sv.json", "application/json"),
        ("/locales/en.json", "application/json"),
        ("/canvas_edges.js", "javascript"),
        ("/canvas_whatif.js", "javascript"),
        ("/lenses.js", "javascript"),
        ("/spotlight.js", "javascript"),
        ("/actions.js", "javascript"),
        ("/live.js", "javascript"),
        ("/panel_views.js", "javascript"),
        ("/prefs.js", "javascript"),
    ] {
        let resp = http_request(port, "GET", path, &[], "");
        assert_eq!(resp.status, 200, "GET {path} gav {}", resp.status);
        let ct = resp.headers.get("content-type").cloned().unwrap_or_default();
        assert!(ct.contains(mime_sub), "Fel Content-Type för {path}: {ct}");
        assert!(!resp.body.contains('\u{FFFD}'), "Mojibake i {path}");
    }

    let health = http_request(port, "GET", "/api/health", &[], "");
    assert_eq!(health.status, 200);
    assert!(health.body.contains("\"ok\":true"));

    let model1 = http_request(port, "GET", "/api/model", &[], "");
    assert_eq!(model1.status, 200);
    let json1: serde_json::Value = serde_json::from_str(&model1.body).unwrap();
    assert_eq!(json1["project"], "ServerTest");
    assert_eq!(json1["read_only"], false);
    let docs1 = json1["docs"].as_array().expect("docs-array i UiModel");
    assert_eq!(docs1.len(), 1);
    assert_eq!(docs1[0]["id"], "guide");
    assert_eq!(docs1[0]["exists"], true);
    assert_eq!(docs1[0]["headings"][0], "Serverguide");

    let contracts = http_request(port, "GET", "/api/contracts?target=cli&neighbors=1", &[], "");
    assert_eq!(contracts.status, 200);
    let c_json: serde_json::Value = serde_json::from_str(&contracts.body).unwrap();
    assert_eq!(c_json["block"]["block_id"], "cli");
    assert_eq!(c_json["neighbors"][0]["block_id"], "model");
    assert_eq!(c_json["neighbors"][0]["files"][0]["contracts"][0]["name"], "x");
    assert_eq!(http_request(port, "GET", "/api/contracts", &[], "").status, 400);
    assert_eq!(http_request(port, "GET", "/api/contracts?target=missing", &[], "").status, 404);

    // Ogiltig JSON, NaN, för stor body och främmande Origin ska avvisas utan att röra disk
    let bad_json = http_request(port, "POST", "/api/layout", &[], "{trasig");
    assert_eq!(bad_json.status, 400);
    let bad_nan = http_request(
        port,
        "POST",
        "/api/layout",
        &[],
        r#"{"schema_version":1,"zones":{"app":{"x":null,"y":10}}}"#,
    );
    assert_eq!(bad_nan.status, 400);
    let bad_origin = http_request(
        port,
        "POST",
        "/api/layout",
        &[("Origin", "https://evil.example")],
        r#"{"schema_version":1,"zones":{"app":{"x":10,"y":20}}}"#,
    );
    assert_eq!(bad_origin.status, 403);
    let huge = "a".repeat(300_000);
    let bad_size = http_request(port, "POST", "/api/layout", &[], &huge);
    assert_eq!(bad_size.status, 413);
    let bad_lang = http_request(
        port,
        "POST",
        "/api/layout",
        &[],
        r#"{"schema_version":1,"lang":"xx","zones":{"app":{"x":10,"y":20}}}"#,
    );
    assert_eq!(bad_lang.status, 400);
    let bad_theme = http_request(
        port,
        "POST",
        "/api/layout",
        &[],
        r#"{"schema_version":1,"theme":"neon","zones":{"app":{"x":10,"y":20}}}"#,
    );
    assert_eq!(bad_theme.status, 400);
    assert!(!layout_path.exists());

    // Giltig layoutsparning (inkl. sparat språk och tema)
    let save_resp = http_request(
        port,
        "POST",
        "/api/layout",
        &[("Content-Type", "application/json")],
        r#"{"schema_version":1,"lang":"en","theme":"colorblind","zones":{"app":{"x":333,"y":111}}}"#,
    );
    assert_eq!(save_resp.status, 200, "body: {}", save_resp.body);
    assert!(save_resp.body.contains("\"saved\":true"));
    assert!(layout_path.is_file());

    let model2 = http_request(port, "GET", "/api/model", &[], "");
    let json2: serde_json::Value = serde_json::from_str(&model2.body).unwrap();
    assert_eq!(json2["lang"], "en");
    assert_eq!(json2["theme"], "colorblind");
    let app_zone = json2["zones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|z| z["id"] == "app")
        .unwrap();
    assert!((app_zone["rect"]["x"].as_f64().unwrap() - 333.0).abs() < 1e-6);

    let reset_resp = http_request(port, "POST", "/api/layout/reset", &[], "");
    assert_eq!(reset_resp.status, 200);
    assert!(!layout_path.exists(), "reset ska ta bort sparad layoutfil");

    handle.shutdown();
}

#[test]
fn local_server_read_only_never_writes_target_directory() {
    let repo = setup_test_project();
    let root = repo.path();
    let before = snapshot_tree(root);

    let handle = start_ui_server(UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path: root.join("docs").join("arch.json"),
        cache_path: None,
        layout_read_path: Some(root.join("docs").join("arch.layout.json")),
        layout_write_path: None,
        proposals_dir: Some(root.join(".nordarch").join("proposals")),
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    })
    .expect("start_ui_server read_only");
    let port = handle.port();

    let model = http_request(port, "GET", "/api/model", &[], "");
    let json: serde_json::Value = serde_json::from_str(&model.body).unwrap();
    assert_eq!(json["read_only"], true);

    let save_resp = http_request(
        port,
        "POST",
        "/api/layout",
        &[],
        r#"{"schema_version":1,"zones":{"app":{"x":500,"y":200}}}"#,
    );
    assert_eq!(save_resp.status, 200);
    assert!(save_resp.body.contains("\"saved\":false"));
    assert!(save_resp.body.contains("\"read_only\":true"));

    let reset_resp = http_request(port, "POST", "/api/layout/reset", &[], "");
    assert_eq!(reset_resp.status, 200);
    assert!(reset_resp.body.contains("\"read_only\":true"));

    // Skrivskyddat läge måste returnera 403 på samtliga skrivande API-endpoints
    for (ep, body) in [
        ("/api/block", r#"{"id":"x","zone":"app","summary":"X"}"#),
        ("/api/block/update", r#"{"id":"cli","summary":"X"}"#),
        ("/api/matrix", r#"{"matrix":"m","cell":"0:0","row":"R","col":"C","expect":"E","owner":"cli"}"#),
        ("/api/drift/approve", r#"{"path":"src/ny.py","block":"cli"}"#),
        ("/api/drift/reject", r#"{"path":"src/ny.py"}"#),
    ] {
        let resp = http_request(port, "POST", ep, &[("Content-Type", "application/json")], body);
        assert_eq!(resp.status, 403, "{ep} ska ge 403 i skrivskyddat läge");
    }

    handle.shutdown();
    assert_eq!(
        before,
        snapshot_tree(root),
        "Skrivskyddat läge får aldrig skapa eller ändra filer i målmappen"
    );
}

#[test]
fn local_server_write_endpoints_mutate_arch_and_proposals_atomically() {
    let repo = setup_test_project();
    let root = repo.path();
    write_utf8(&root.join("src/drift_1.py"), "# drift 1\n");
    write_utf8(&root.join("src/drift_2.py"), "# drift 2\n");
    let props_dir = root.join(".nordarch").join("proposals");
    write_proposal_atomic(
        &props_dir,
        &ProposalSpec {
            schema_version: 1,
            id: "prop_http".to_string(),
            author: Some("agent".to_string()),
            reason: "Mappa drift_1".to_string(),
            payload: ProposalPayload::DriftMap {
                path: "src/drift_1.py".to_string(),
                block: "cli".to_string(),
            },
        },
    )
    .unwrap();

    let handle = start_ui_server(UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path: root.join("docs").join("arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: Some(root.join("docs").join("arch.layout.json")),
        proposals_dir: Some(props_dir.clone()),
        user_prefs_path: None,
        arch_write_enabled: true,
        default_base_ref: None,
        port: 0,
    })
    .unwrap();
    let port = handle.port();

    // Främmande Origin -> 403, ogiltig payload -> 400
    let bad_origin = http_request(
        port,
        "POST",
        "/api/block",
        &[("Origin", "https://evil.example")],
        r#"{"id":"new_b","zone":"app","summary":"Ny"}"#,
    );
    assert_eq!(bad_origin.status, 403);
    let bad_block = http_request(port, "POST", "/api/block", &[], r#"{"id":"../bad","zone":"app","summary":"X"}"#);
    assert_eq!(bad_block.status, 400);

    // POST /api/block + /api/block/update + /api/matrix
    let add_b = http_request(
        port,
        "POST",
        "/api/block",
        &[],
        r#"{"id":"new_b","zone":"app","status":"planned","summary":"Planerad kloss"}"#,
    );
    assert_eq!(add_b.status, 200, "{}", add_b.body);

    let upd_b = http_request(
        port,
        "POST",
        "/api/block/update",
        &[],
        r#"{"id":"new_b","summary":"Uppdaterad kloss"}"#,
    );
    assert_eq!(upd_b.status, 200, "{}", upd_b.body);

    let mat = http_request(
        port,
        "POST",
        "/api/matrix",
        &[],
        r#"{"matrix":"edges","name":"Kantfall","cell":"0:0","row":"Tom","col":"Standard","expect":"Fel","owner":"new_b"}"#,
    );
    assert_eq!(mat.status, 200, "{}", mat.body);

    // POST /api/drift/approve (proposal) + /api/drift/reject (fil)
    let app_p = http_request(port, "POST", "/api/drift/approve", &[], r#"{"proposal_id":"prop_http"}"#);
    assert_eq!(app_p.status, 200, "{}", app_p.body);
    assert!(!props_dir.join("prop_http.json").exists());

    let rej_f = http_request(port, "POST", "/api/drift/reject", &[], r#"{"path":"src/drift_2.py"}"#);
    assert_eq!(rej_f.status, 200, "{}", rej_f.body);

    let spec = load_arch_spec(&root.join("docs").join("arch.json")).unwrap();
    let new_b = spec.blocks.iter().find(|b| b.id == "new_b").unwrap();
    assert_eq!(new_b.status, BlockStatus::Planned);
    assert_eq!(new_b.summary, "Uppdaterad kloss");
    assert_eq!(spec.matrices.len(), 1);
    assert_eq!(spec.rules.rejected_paths, vec!["src/drift_2.py"]);
    assert!(spec
        .blocks
        .iter()
        .find(|b| b.id == "cli")
        .unwrap()
        .paths
        .contains(&"src/drift_1.py".to_string()));

    handle.shutdown();
}
