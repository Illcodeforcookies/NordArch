mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{format_setup, FormatOptions, OutputLang};
use nordarch::analyzer::{
    plan_project_setup, InitDiscovery, SetupExistingState, SetupStepStatus,
};
use nordarch::scanner_cs::{parse_csproj_usings, parse_sln_projects};
use nordarch::schema::ObservedFile;
use nordarch::storage::{
    apply_setup_plan, inspect_setup_state, load_user_prefs, record_recent_project,
    save_user_prefs_atomic, RecentProject, UserPrefsSpec,
};
use std::path::PathBuf;
use std::process::Command;

#[test]
fn parse_sln_projects_handles_bom_slashes_folders_and_sorting() {
    let sln = concat!(
        "\u{FEFF}Microsoft Visual Studio Solution File, Format Version 12.00\r\n",
        "Project(\"{2150E333-8FDC-42A3-9474-1A3956D46DE8}\") = \"Solution Items\", \"Solution Items\", \"{11111111-1111-1111-1111-111111111111}\"\r\n",
        "EndProject\r\n",
        "Project(\"{2150e333-8fdc-42a3-9474-1a3956d46de8}\") = \"Docs\", \"Docs\", \"{22222222-2222-2222-2222-222222222222}\"\r\n",
        "EndProject\r\n",
        "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"NordUi\", \".\\src\\NordUi\\NordUi.csproj\", \"{33333333-3333-3333-3333-333333333333}\"\r\n",
        "EndProject\r\n",
        "Project(\"{9A19103F-16F7-4668-BE54-9A1E7A4F7556}\") = \"DemoModule\", \"src/DemoModule\\DemoModule.csproj\", \"{44444444-4444-4444-4444-444444444444}\"\r\n",
        "EndProject\r\n",
        "Project(\"{8BC9CEB8-8B4A-11D0-8D11-00A0C91BC942}\") = \"Native\", \"native\\Native.vcxproj\", \"{55555555-5555-5555-5555-555555555555}\"\r\n",
        "EndProject\r\n",
    );

    let info = parse_sln_projects("NordSuite.sln", sln);
    assert_eq!(info.path, "NordSuite.sln");
    assert_eq!(info.name, "NordSuite");
    assert_eq!(info.projects.len(), 2);
    assert_eq!(info.projects[0].name, "DemoModule");
    assert_eq!(info.projects[0].path, "src/DemoModule/DemoModule.csproj");
    assert_eq!(info.projects[0].dir, "src/DemoModule");
    assert_eq!(info.projects[1].name, "NordUi");
    assert_eq!(info.projects[1].path, "src/NordUi/NordUi.csproj");
    assert_eq!(info.projects[1].dir, "src/NordUi");

    // Relativ sökväg från undermapp med .. (och säkert skydd mot läckage ovanför roten)
    let sub_sln = concat!(
        "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"Core\", \"..\\Core\\Core.csproj\", \"{A}\"\r\n",
        "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"Escape\", \"..\\..\\Outside\\Bad.csproj\", \"{B}\"\r\n",
    );
    let sub_info = parse_sln_projects("solutions\\App.sln", sub_sln);
    assert_eq!(sub_info.name, "App");
    assert_eq!(sub_info.projects.len(), 1);
    assert_eq!(sub_info.projects[0].path, "Core/Core.csproj");
    assert_eq!(sub_info.projects[0].dir, "Core");
}

#[test]
fn parse_csproj_usings_extracts_and_normalizes_project_references() {
    let xml = r#"
    <Project Sdk="Microsoft.NET.Sdk">
      <ItemGroup>
        <Using Include="System.Linq" />
        <ProjectReference Include="..\DemoModule\DemoModule.csproj" />
        <ProjectReference Include="..\DemoCore\DemoCore.csproj; ..\DemoModule\DemoModule.csproj" />
        <ProjectReference Include="..\..\..\OutsideRoot\Leak.csproj" />
      </ItemGroup>
    </Project>
    "#;

    let info = parse_csproj_usings("src\\NordApp\\NordApp.csproj", xml);
    assert_eq!(info.path, "src/NordApp/NordApp.csproj");
    assert_eq!(info.dir, "src/NordApp");
    assert_eq!(info.global_usings, vec!["csproj_using::System.Linq"]);
    assert_eq!(
        info.project_refs,
        vec![
            "src/DemoCore/DemoCore.csproj".to_string(),
            "src/DemoModule/DemoModule.csproj".to_string(),
        ]
    );
}

fn sample_discovery(project: &str) -> InitDiscovery {
    InitDiscovery {
        project: project.to_string(),
        languages: vec!["rust".to_string()],
        roots: vec!["src".to_string()],
        files: vec![ObservedFile {
            path: "src/lib.rs".to_string(),
            lines: 20,
            language: Some("rust".to_string()),
            ..ObservedFile::default()
        }],
        docs: Vec::new(),
    }
}

#[test]
fn setup_plan_dry_run_write_idempotent_preserve_and_force() {
    let dir = TempDirGuard::new("setup_flow");
    let root = dir.path();
    let arch_path = root.join("docs").join("arch.json");
    write_utf8(&root.join("src").join("lib.rs"), "pub fn hello() {}\n");

    // 1. Dry-run ska lämna filsystemet helt orört
    let before = snapshot_tree(root);
    let existing0 = inspect_setup_state(root, &arch_path).unwrap();
    assert_eq!(existing0, SetupExistingState::default());

    let plan0 = plan_project_setup(&sample_discovery("DemoApp"), &existing0, true, false);
    assert_eq!(plan0.actions.len(), 3);
    assert!(plan0
        .actions
        .iter()
        .all(|a| a.status == SetupStepStatus::Create));

    let preview_sv = format_setup(
        &plan0,
        false,
        &FormatOptions {
            max_tokens: 220,
            json: false,
            lang: OutputLang::Sv,
        },
    );
    assert!(preview_sv.contains("SETUP DemoApp"));
    assert!(preview_sv.contains("--write"));
    let preview_json = format_setup(
        &plan0,
        false,
        &FormatOptions {
            max_tokens: 220,
            json: true,
            lang: OutputLang::En,
        },
    );
    assert!(preview_json.contains("\"written\": false"));
    assert_eq!(snapshot_tree(root), before);

    // 2. --write skapar docs/arch.json, AGENTS.md och hook
    let written1 = apply_setup_plan(root, &arch_path, &plan0).unwrap();
    assert_eq!(written1.len(), 3);
    assert!(arch_path.is_file());
    let agents_txt = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
    assert!(agents_txt.contains("<!-- nordarch:setup:start -->"));
    assert!(agents_txt.contains("nordarch brief"));
    assert!(agents_txt.contains("nordarch refs"));
    assert!(agents_txt.contains("nordarch api"));
    assert!(agents_txt.contains("nordarch why"));
    assert!(agents_txt.contains("nordarch cleanup"));
    assert!(agents_txt.contains("nordarch heat"));
    assert!(agents_txt.contains("nordarch dupes"));
    assert!(agents_txt.contains("nordarch check --strict"));
    let hook_txt =
        std::fs::read_to_string(root.join(".agents").join("hooks").join("nordarch-check.ps1"))
            .unwrap();
    assert!(hook_txt.contains("nordarch check --strict"));
    assert!(hook_txt.contains("nordarch dupes"));

    // 3. Idempotent omkörning ger 0 nya skrivningar
    let snap_after_write = snapshot_tree(root);
    let existing1 = inspect_setup_state(root, &arch_path).unwrap();
    let plan1 = plan_project_setup(&sample_discovery("DemoApp"), &existing1, true, false);
    assert!(plan1
        .actions
        .iter()
        .all(|a| a.status == SetupStepStatus::Keep));
    let written2 = apply_setup_plan(root, &arch_path, &plan1).unwrap();
    assert!(written2.is_empty());
    assert_eq!(snapshot_tree(root), snap_after_write);

    // 4. Befintlig AGENTS.md utan markörer bevaras vid Update
    let custom_header = "# Egen projektregel\nBehåll denna rad exakt!\n";
    write_utf8(&root.join("AGENTS.md"), custom_header);
    let existing2 = inspect_setup_state(root, &arch_path).unwrap();
    let plan2 = plan_project_setup(&sample_discovery("DemoApp"), &existing2, false, false);
    assert_eq!(plan2.actions[1].status, SetupStepStatus::Update);
    let written3 = apply_setup_plan(root, &arch_path, &plan2).unwrap();
    assert_eq!(written3, vec!["AGENTS.md".to_string()]);
    let updated_agents = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
    assert!(updated_agents.starts_with(custom_header));
    assert!(updated_agents.contains("Architecture & Low-Token Navigation"));
    assert!(updated_agents.contains("nordarch why"));
    assert!(updated_agents.contains("nordarch cleanup"));
    assert!(updated_agents.contains("nordarch heat"));
    assert!(updated_agents.contains("nordarch dupes"));

    // 5. --force skriver över markerade blocket (med SV) och behåller egen text utanför markörerna
    let existing3 = inspect_setup_state(root, &arch_path).unwrap();
    let plan3 = plan_project_setup(&sample_discovery("DemoApp"), &existing3, true, true);
    assert!(plan3
        .actions
        .iter()
        .all(|a| a.status == SetupStepStatus::Overwrite));
    let written4 = apply_setup_plan(root, &arch_path, &plan3).unwrap();
    assert_eq!(written4.len(), 3);
    let forced_agents = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
    assert!(forced_agents.contains("Behåll denna rad exakt!"));
    assert!(forced_agents.contains("Arkitektur & Token-snål navigation"));
    assert!(!forced_agents.contains("Architecture & Low-Token Navigation"));
}

#[test]
fn user_prefs_load_save_validate_and_record_recent_projects() {
    let dir = TempDirGuard::new("user_prefs");
    let prefs_path = dir.path().join("nordarch.prefs.json");

    // Saknad fil ger standardvärden (Obsidian Charcoal = "dark")
    let def = load_user_prefs(&prefs_path).unwrap();
    assert_eq!(def.schema_version, 1);
    assert_eq!(def.theme.as_deref(), Some("dark"));
    assert!(def.recent_projects.is_empty());

    // Ogiltigt tema och språk avvisas
    let bad_theme = UserPrefsSpec {
        theme: Some("neon_rainbow".to_string()),
        ..UserPrefsSpec::default()
    };
    assert!(save_user_prefs_atomic(&prefs_path, &bad_theme).is_err());

    let bad_lang = UserPrefsSpec {
        lang: Some("de".to_string()),
        ..UserPrefsSpec::default()
    };
    assert!(save_user_prefs_atomic(&prefs_path, &bad_lang).is_err());

    // Max 20 unika poster bevaras vid sparning
    let many: Vec<RecentProject> = (0..25)
        .map(|i| RecentProject {
            name: format!("Proj{i}"),
            root: format!("D:\\Temp\\Proj{i}"),
        })
        .collect();
    let full = UserPrefsSpec {
        schema_version: 1,
        theme: Some("nordic_pine".to_string()),
        lang: Some("sv".to_string()),
        browser: Some("edge".to_string()),
        recent_projects: many,
    };
    save_user_prefs_atomic(&prefs_path, &full).unwrap();
    let loaded = load_user_prefs(&prefs_path).unwrap();
    assert_eq!(loaded.theme.as_deref(), Some("nordic_pine"));
    assert_eq!(loaded.lang.as_deref(), Some("sv"));
    assert_eq!(loaded.recent_projects.len(), 20);

    // record_recent_project ignorerar mapp utan docs/arch.json
    let no_arch = dir.path().join("no_arch");
    std::fs::create_dir_all(&no_arch).unwrap();
    let after_skip = record_recent_project(&prefs_path, "NoArch", &no_arch).unwrap();
    assert!(!after_skip.recent_projects.iter().any(|p| p.name == "NoArch"));

    // record_recent_project lägger till giltiga projekt och flyttar återbesökt projekt överst
    let proj_a = dir.path().join("proj_a");
    let proj_b = dir.path().join("proj_b");
    write_utf8(&proj_a.join("docs").join("arch.json"), "{}");
    write_utf8(&proj_b.join("docs").join("arch.json"), "{}");

    let after_a = record_recent_project(&prefs_path, "Alpha", &proj_a).unwrap();
    assert_eq!(after_a.recent_projects[0].name, "Alpha");
    let after_b = record_recent_project(&prefs_path, "Beta", &proj_b).unwrap();
    assert_eq!(after_b.recent_projects[0].name, "Beta");
    assert_eq!(after_b.recent_projects[1].name, "Alpha");
    let after_a_again = record_recent_project(&prefs_path, "Alpha", &proj_a).unwrap();
    assert_eq!(after_a_again.recent_projects[0].name, "Alpha");
    assert_eq!(after_a_again.recent_projects[1].name, "Beta");
    assert_eq!(
        after_a_again
            .recent_projects
            .iter()
            .filter(|p| p.name == "Alpha")
            .count(),
        1
    );
}

#[test]
fn install_ps1_dry_run_exits_zero_without_modifying_files() {
    let dir = TempDirGuard::new("install_dry_run");
    let target_dir = dir.path().join("fake_bin");
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("scripts")
        .join("install.ps1");
    assert!(script.is_file(), "scripts/install.ps1 måste finnas");

    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.to_string_lossy(),
            "-TargetDir",
            &target_dir.to_string_lossy(),
            "-SkipBuild",
            "-DryRun",
        ])
        .output()
        .expect("kunde inte starta powershell för install.ps1 -DryRun");

    assert!(
        output.status.success(),
        "install.ps1 -DryRun misslyckades: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("[DryRun]"),
        "förväntade [DryRun]-utdata, fick: {stdout}"
    );
    assert!(
        !target_dir.exists(),
        "-DryRun får inte skapa målmappen på disk"
    );
}

#[test]
fn parse_sln_handles_utf8_swedish_and_malformed_lines_and_server_projects_api_enforces_guards() {
    let sln = "\u{feff}Microsoft Visual Studio Solution File\r\n\
Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"VägKärna\", \"src\\VägKärna\\VägKärna.csproj\", \"{1111}\"\r\n\
EndProject\r\n\
Project(\"BROKEN LINE WITHOUT QUOTES\r\n";
    let parsed = parse_sln_projects("Anläggning.sln", sln);
    assert_eq!(parsed.name, "Anläggning");
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].name, "VägKärna");
    assert_eq!(parsed.projects[0].path, "src/VägKärna/VägKärna.csproj");

    // HTTP-verifiering av /api/projects, /api/prefs och /api/projects/switch inkl. 403/400/read-only
    let dir = TempDirGuard::new("srv_projects_api");
    let proj_a = dir.path().join("A");
    let proj_b = dir.path().join("B");
    let empty_dir = dir.path().join("Empty");
    let code_no_arch = dir.path().join("CodePreview");
    let hidden_skip = dir.path().join(".hidden_skip");
    let node_mods = dir.path().join("node_modules");
    std::fs::create_dir_all(&empty_dir).unwrap();
    write_utf8(&code_no_arch.join("src/helper.py"), "def add_one(x: int) -> int:\n    return x + 1\n");
    std::fs::create_dir_all(&hidden_skip).unwrap();
    std::fs::create_dir_all(&node_mods).unwrap();
    for (p, name) in [(&proj_a, "ProjA"), (&proj_b, "ProjB")] {
        write_utf8(
            &p.join("docs/arch.json"),
            &format!(
                r#"{{"schema_version":1,"meta":{{"project":"{name}","languages":["python"],"roots":["src"]}},"rules":{{"max_file_lines":600,"allow_cycles":false,"unmapped_file_mode":"warn_quarantine"}},"zones":[{{"id":"core","name":"Grund","layer":0,"allowed_deps":[]}}],"blocks":[{{"id":"m","zone":"core","status":"active","summary":"M","paths":["src/*.py"]}}]}}"#
            ),
        );
        write_utf8(&p.join("src/a.py"), "x = 1\n");
    }
    let prefs_file = dir.path().join("prefs.json");
    let handle = nordarch::local_server::start_ui_server(nordarch::local_server::UiServerConfig {
        project_root: proj_a.clone(),
        arch_path: proj_a.join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: Some(prefs_file.clone()),
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    })
    .unwrap();
    let port = handle.port();
    let send = |target_port: u16, method: &str, path: &str, origin: Option<&str>, body: &str| -> (u16, String) {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(("127.0.0.1", target_port)).unwrap();
        let mut req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{target_port}\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
        if let Some(o) = origin {
            req.push_str(&format!("Origin: {o}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(body);
        s.write_all(req.as_bytes()).unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let pos = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let st: u16 = String::from_utf8_lossy(&raw[..pos]).lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
        (st, String::from_utf8(raw[pos + 4..].to_vec()).unwrap())
    };
    let ok_origin = format!("http://127.0.0.1:{port}");
    let (st_evil, _) = send(port, "POST", "/api/prefs", Some("https://evil.test"), r#"{"theme":"nordic_pine"}"#);
    assert_eq!(st_evil, 403);
    let (st_bad_theme, _) = send(port, "POST", "/api/prefs", Some(&ok_origin), r#"{"theme":"neon_invalid"}"#);
    assert_eq!(st_bad_theme, 400);
    let (st_ok_prefs, body_ok_prefs) = send(port, "POST", "/api/prefs", Some(&ok_origin), r#"{"theme":"nordic_pine","browser":"edge"}"#);
    assert_eq!(st_ok_prefs, 200);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&body_ok_prefs).unwrap()["browser"], "edge");
    let (st_bad_browser, _) = send(port, "POST", "/api/prefs", Some(&ok_origin), r#"{"browser":"netscape"}"#);
    assert_eq!(st_bad_browser, 400);
    let (st_bad_sw, _) = send(port, "POST", "/api/projects/switch", Some(&ok_origin), &serde_json::json!({"root": empty_dir.to_string_lossy()}).to_string());
    assert_eq!(st_bad_sw, 400);
    let (st_prev_sw, body_prev_sw) = send(port, "POST", "/api/projects/switch", Some(&ok_origin), &serde_json::json!({"root": code_no_arch.to_string_lossy()}).to_string());
    assert_eq!(st_prev_sw, 200, "{body_prev_sw}");
    let prev_v: serde_json::Value = serde_json::from_str(&body_prev_sw).unwrap();
    assert_eq!(prev_v["preview"], true);
    assert_eq!(prev_v["read_only"], true);
    assert!(!code_no_arch.join("docs").exists(), "förhandsvisning får inte skapa docs/");
    let (st_prev_mod, _) = send(port, "GET", "/api/model", None, "");
    assert_eq!(st_prev_mod, 200);
    let (st_prev_fp, _) = send(port, "GET", "/api/fingerprint", None, "");
    assert_eq!(st_prev_fp, 200);
    let (st_prev_blk, _) = send(port, "POST", "/api/block", Some(&ok_origin), r#"{"id":"x","zone":"core","summary":"X"}"#);
    assert_eq!(st_prev_blk, 403);
    let (st_ok_sw, body_sw) = send(port, "POST", "/api/projects/switch", Some(&ok_origin), &serde_json::json!({"root": proj_b.to_string_lossy()}).to_string());
    assert_eq!(st_ok_sw, 200, "{body_sw}");
    let sw_v: serde_json::Value = serde_json::from_str(&body_sw).unwrap();
    assert_eq!(sw_v["project"], "ProjB");
    assert_eq!(sw_v["preview"], false);
    assert_eq!(sw_v["read_only"], true, "skrivskydd måste bevaras vid projektbyte");

    // Verifiera /api/projects/browse (standard föräldramapp, is_code_project, filtrering, ?path=..., Origin-spärr och 400 vid saknad mapp)
    let (st_br_evil, _) = send(port, "GET", "/api/projects/browse", Some("https://evil.test"), "");
    assert_eq!(st_br_evil, 403);
    let (st_br_miss, _) = send(port, "GET", "/api/projects/browse?path=Z%3A%5Csaknad_nordarch_mapp_999", Some(&ok_origin), "");
    assert_eq!(st_br_miss, 400);
    let (st_br_def, body_br_def) = send(port, "GET", "/api/projects/browse", Some(&ok_origin), "");
    assert_eq!(st_br_def, 200, "{body_br_def}");
    let br_v: serde_json::Value = serde_json::from_str(&body_br_def).unwrap();
    let entries = br_v["entries"].as_array().unwrap();
    assert!(entries.iter().any(|e| e["name"] == "A" && e["has_arch"] == true && e["project_name"] == "ProjA"));
    assert!(entries.iter().any(|e| e["name"] == "B" && e["has_arch"] == true));
    assert!(entries.iter().any(|e| e["name"] == "CodePreview" && e["has_arch"] == false && e["is_code_project"] == true));
    assert!(entries.iter().any(|e| e["name"] == "Empty" && e["has_arch"] == false && e["is_code_project"] == false));
    assert!(!entries.iter().any(|e| e["name"] == ".hidden_skip" || e["name"] == "node_modules"));
    let enc_empty = empty_dir.to_string_lossy().replace('\\', "/").replace(' ', "%20");
    let (st_br_empty, body_br_empty) = send(port, "GET", &format!("/api/projects/browse?path={enc_empty}"), Some(&ok_origin), "");
    assert_eq!(st_br_empty, 200, "{body_br_empty}");
    let br_empty_v: serde_json::Value = serde_json::from_str(&body_br_empty).unwrap();
    assert_eq!(br_empty_v["current_has_arch"], false);
    assert!(br_empty_v["parent_path"].is_string());
    assert_eq!(br_empty_v["entries"].as_array().unwrap().len(), 0);

    // /api/projects ska automatiskt hitta syskonmappar med docs/arch.json även utan prefs-historik
    let empty_prefs = dir.path().join("empty_prefs.json");
    let handle2 = nordarch::local_server::start_ui_server(nordarch::local_server::UiServerConfig {
        project_root: proj_a.clone(),
        arch_path: proj_a.join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: Some(empty_prefs),
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    })
    .unwrap();
    let (st_proj, body_proj) = send(handle2.port(), "GET", "/api/projects", None, "");
    assert_eq!(st_proj, 200);
    let pj: serde_json::Value = serde_json::from_str(&body_proj).unwrap();
    let names: Vec<&str> = pj["projects"].as_array().unwrap().iter().filter_map(|v| v["name"].as_str()).collect();
    assert!(names.contains(&"ProjA") && names.contains(&"ProjB"), "Saknar syskonprojekt i /api/projects: {names:?}");
    assert!(!names.contains(&"Empty"), "Mapp utan docs/arch.json får ej listas: {names:?}");
    handle2.shutdown();
    handle.shutdown();
}

#[test]
fn server_setup_api_enforces_readonly_and_activates_preview_project() {
    use std::io::{Read, Write};
    let dir = TempDirGuard::new("srv_setup");
    let proj_a = dir.path().join("A");
    let code_new = dir.path().join("NewPy");
    write_utf8(&proj_a.join("docs/arch.json"), r#"{"schema_version":1,"meta":{"project":"ProjA","languages":["python"],"roots":["src"]},"rules":{"max_file_lines":600,"allow_cycles":false,"unmapped_file_mode":"warn_quarantine"},"zones":[{"id":"core","name":"Grund","layer":0,"allowed_deps":[]}],"blocks":[{"id":"m","zone":"core","status":"active","summary":"M","paths":["src/*.py"]}]}"#);
    write_utf8(&proj_a.join("src/a.py"), "x = 1\n");
    write_utf8(&code_new.join("src/calc.py"), "def f(): return 1\n");
    let send = |port: u16, method: &str, path: &str, origin: Option<&str>, body: &str| -> (u16, String) {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
        if let Some(o) = origin { req.push_str(&format!("Origin: {o}\r\n")); }
        req.push_str("\r\n");
        req.push_str(body);
        s.write_all(req.as_bytes()).unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let pos = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let st = String::from_utf8_lossy(&raw[..pos]).lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
        (st, String::from_utf8(raw[pos + 4..].to_vec()).unwrap())
    };
    let ro = nordarch::local_server::start_ui_server(nordarch::local_server::UiServerConfig {
        project_root: code_new.clone(), arch_path: code_new.join("docs/arch.json"), cache_path: None,
        layout_read_path: None, layout_write_path: None, proposals_dir: None,
        user_prefs_path: Some(dir.path().join("ro_prefs.json")), arch_write_enabled: false, default_base_ref: None, port: 0,
    }).unwrap();
    let ro_ori = format!("http://127.0.0.1:{}", ro.port());
    let (_, ro_p) = send(ro.port(), "GET", "/api/projects", None, "");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&ro_p).unwrap()["can_activate"], false);
    assert_eq!(send(ro.port(), "GET", "/api/projects/setup?lang=sv", Some(&ro_ori), "").0, 403);
    assert_eq!(send(ro.port(), "POST", "/api/projects/setup", Some(&ro_ori), r#"{"lang":"sv"}"#).0, 403);
    assert!(!code_new.join("docs").exists());
    ro.shutdown();

    let prefs = dir.path().join("rw_prefs.json");
    let rw = nordarch::local_server::start_ui_server(nordarch::local_server::UiServerConfig {
        project_root: proj_a.clone(), arch_path: proj_a.join("docs/arch.json"), cache_path: None,
        layout_read_path: None, layout_write_path: None, proposals_dir: None,
        user_prefs_path: Some(prefs.clone()), arch_write_enabled: true, default_base_ref: None, port: 0,
    }).unwrap();
    let ori = format!("http://127.0.0.1:{}", rw.port());
    assert_eq!(send(rw.port(), "POST", "/api/projects/switch", Some(&ori), &serde_json::json!({"root": code_new.to_string_lossy()}).to_string()).0, 200);
    let (_, pj1) = send(rw.port(), "GET", "/api/projects", None, "");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&pj1).unwrap()["can_activate"], true);
    let (st_g, b_g) = send(rw.port(), "GET", "/api/projects/setup?lang=sv", Some(&ori), "");
    assert_eq!(st_g, 200, "{b_g}");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&b_g).unwrap()["actions"].as_array().unwrap().len(), 3);
    assert!(!code_new.join("docs").exists(), "GET setup får inte skriva filer");
    assert_eq!(send(rw.port(), "POST", "/api/projects/setup", Some("https://evil.test"), r#"{"lang":"sv"}"#).0, 403);
    let (st_p, b_p) = send(rw.port(), "POST", "/api/projects/setup", Some(&ori), r#"{"lang":"sv"}"#);
    assert_eq!(st_p, 200, "{b_p}");
    assert!(code_new.join("docs/arch.json").is_file() && code_new.join("AGENTS.md").is_file());
    assert!(code_new.join(".agents/hooks/nordarch-check.ps1").is_file());
    let (_, pj2) = send(rw.port(), "GET", "/api/projects", None, "");
    let v2: serde_json::Value = serde_json::from_str(&pj2).unwrap();
    assert_eq!((&v2["read_only"], &v2["preview"], &v2["can_activate"]), (&serde_json::json!(false), &serde_json::json!(false), &serde_json::json!(false)));
    assert!(std::fs::read_to_string(&prefs).unwrap().contains("NewPy"));
    rw.shutdown();
}
