mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::local_server::{start_ui_server, UiServerConfig};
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
        .set_read_timeout(Some(Duration::from_secs(5)))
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
        ("/panel.js", "javascript"),
        ("/prompt.js", "javascript"),
        ("/i18n.js", "javascript"),
        ("/spotlight.js", "javascript"),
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

    handle.shutdown();
    assert_eq!(
        before,
        snapshot_tree(root),
        "Skrivskyddat läge får aldrig skapa eller ändra filer i målmappen"
    );
}
