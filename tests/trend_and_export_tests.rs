mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{estimate_tokens, format_trend, FormatOptions, OutputLang};
use nordarch::analyzer::{
    build_trend_report, compute_ui_model, evaluate_architecture_with_docs, render_ui_model_svg,
    trend_point_from_analysis, TrendPoint, TrendReport,
};
use nordarch::schema::{ArchSpec, ObservedFile};
use nordarch::storage::collect_git_trend_points;
use std::path::Path;
use std::process::Command;

fn run_git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "gc.auto=0",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("git ska kunna köras");
    assert!(
        out.status.success(),
        "git {:?} misslyckades: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn init_git_repo(root: &Path) {
    let status = Command::new("git")
        .args(["init", "-b", "main"])
        .arg(root)
        .output()
        .expect("git init");
    assert!(
        status.status.success(),
        "git init misslyckades: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    run_git(root, &["config", "user.name", "NordArch Test"]);
    run_git(root, &["config", "user.email", "test@nordarch.local"]);
}

fn git_commit(root: &Path, message: &str) {
    run_git(root, &["add", "-A"]);
    run_git(root, &["commit", "-m", message]);
}

fn sample_point(
    commit: &str,
    date: &str,
    subject: &str,
    metrics: (usize, usize, usize, usize, usize),
) -> TrendPoint {
    let (files, red, yellow, cycles, edges) = metrics;
    TrendPoint {
        commit: commit.to_string(),
        short_commit: commit.chars().take(7).collect(),
        date: date.to_string(),
        subject: subject.to_string(),
        file_count: files,
        block_count: 3,
        red_count: red,
        yellow_count: yellow,
        cycle_count: cycles,
        over_limit_files: 0,
        block_edge_count: edges,
    }
}

#[test]
fn build_trend_report_handles_empty_single_and_multi_points_and_analysis_conversion() {
    let empty = build_trend_report("TomtProjekt", Vec::new());
    assert!(empty.points.is_empty());
    assert_eq!(
        (empty.delta_red, empty.delta_yellow, empty.delta_cycles, empty.delta_files, empty.delta_edges),
        (0, 0, 0, 0, 0)
    );

    let single = build_trend_report(
        "EnPunkt",
        vec![sample_point("1111111aaaa", "2026-12-01", "Init", (5, 2, 1, 1, 3))],
    );
    assert_eq!(single.points.len(), 1);
    assert_eq!(
        (single.delta_red, single.delta_yellow, single.delta_cycles, single.delta_files, single.delta_edges),
        (0, 0, 0, 0, 0)
    );

    // Omvänd datumordning sorteras kronologiskt äldst -> nyast
    let multi = build_trend_report(
        "NordArch",
        vec![
            sample_point("3333333cccc", "2026-12-03", "Grönt läge", (8, 0, 0, 0, 4)),
            sample_point("1111111aaaa", "2026-12-01", "Start med fel", (5, 3, 2, 1, 6)),
            sample_point("2222222bbbb", "2026-12-02", "Mellansteg", (7, 1, 1, 0, 5)),
        ],
    );
    assert_eq!(multi.points[0].short_commit, "1111111");
    assert_eq!(multi.points[1].short_commit, "2222222");
    assert_eq!(multi.points[2].short_commit, "3333333");
    assert_eq!(multi.delta_red, -3);
    assert_eq!(multi.delta_yellow, -2);
    assert_eq!(multi.delta_cycles, -1);
    assert_eq!(multi.delta_files, 3);
    assert_eq!(multi.delta_edges, -2);

    // Verifiera trend_point_from_analysis (inkl. over_limit_files och 7-teckens SHA)
    let spec = ArchSpec::from_json_str(
        r#"{
          "schema_version": 1,
          "meta": { "project": "AnalysTest", "languages": ["python"], "roots": ["src"] },
          "rules": { "max_file_lines": 100, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
          "zones": [
            { "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Modell", "paths": ["src/model.py"] },
            { "id": "cli", "zone": "app", "status": "active", "tags": ["io"], "summary": "CLI", "paths": ["src/cli.py"] }
          ]
        }"#,
    )
    .unwrap();
    let files = vec![
        ObservedFile {
            path: "src/model.py".to_string(),
            language: Some("python".to_string()),
            lines: 145,
            size_bytes: 1000,
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/cli.py".to_string(),
            language: Some("python".to_string()),
            lines: 20,
            size_bytes: 200,
            imports: vec!["model".to_string()],
            ..ObservedFile::default()
        },
    ];
    let analysis = evaluate_architecture_with_docs(&spec, &files, &[], false).unwrap();
    let pt = trend_point_from_analysis("abcdef1234567890", "2026-12-17", "Över radtak", &analysis);
    assert_eq!(pt.short_commit, "abcdef1");
    assert_eq!(pt.over_limit_files, 1);
    assert_eq!(pt.file_count, 2);
    assert_eq!(pt.block_count, 2);
    assert_eq!(pt.block_edge_count, 1);
    assert_eq!(pt.cycle_count, 0);
    assert_eq!(pt.red_count, 1);
}

#[test]
fn collect_git_trend_points_tracks_improvement_read_only_and_skips_missing_arch() {
    let repo = TempDirGuard::new("trend_git_repo");
    let root = repo.path();
    init_git_repo(root);

    // Commit 0: äldre commit utan docs/arch.json — ska hoppas över graciöst
    write_utf8(&root.join("README.md"), "# Start\n");
    git_commit(root, "commit 0 utan arch");

    let arch_base = r#"{
      "schema_version": 1,
      "meta": { "project": "TrendProj", "languages": ["python"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren kärna." }
        ]
      },
      "zones": [
        { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [] },
        { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
      ],
      "blocks": [
        { "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/model.py"] },
        { "id": "service", "zone": "app", "status": "active", "tags": ["io"], "summary": "Tjänst", "paths": ["src/service.py"] }
      ]
    }"#;

    // Commit 1: cirkel (model <-> service) + rött zon-/taggbrott (core/pure -> app/io)
    write_utf8(&root.join("docs/arch.json"), arch_base);
    write_utf8(&root.join("src/model.py"), "import service\ndef a():\n    return 1\n");
    write_utf8(&root.join("src/service.py"), "import model\ndef b():\n    return 2\n");
    git_commit(root, "commit 1 cirkel och regelbrott");

    // Commit 2: cirkel & brott fixade, men oregistrerad drift-fil (gul varning)
    write_utf8(&root.join("src/model.py"), "def a():\n    return 1\n");
    write_utf8(&root.join("src/service.py"), "import model\ndef b():\n    return 2\n");
    write_utf8(&root.join("src/orphan.py"), "def extra():\n    return 3\n");
    git_commit(root, "commit 2 gul drift");

    // Commit 3: drift-fil mappad -> 0 röda, 0 gula
    let arch_clean = arch_base.replace(
        r#""paths": ["src/service.py"]"#,
        r#""paths": ["src/service.py", "src/orphan.py"]"#,
    );
    write_utf8(&root.join("docs/arch.json"), &arch_clean);
    git_commit(root, "commit 3 helt grönt");

    // Strikt skrivskyddad kontroll: exakt samma filsystem före och efter!
    let before = snapshot_tree(root);
    let points = collect_git_trend_points(root, &root.join("docs/arch.json"), 6)
        .expect("collect_git_trend_points ska lyckas");
    let after = snapshot_tree(root);
    assert_eq!(before, after, "collect_git_trend_points får aldrig ändra eller skapa filer");

    assert_eq!(points.len(), 3, "commit 0 utan arch.json ska hoppas över");
    assert_eq!(points[0].subject, "commit 1 cirkel och regelbrott");
    assert_eq!(points[1].subject, "commit 2 gul drift");
    assert_eq!(points[2].subject, "commit 3 helt grönt");

    assert!(points[0].red_count > 0 && points[0].cycle_count > 0);
    assert_eq!(points[1].red_count, 0);
    assert!(points[1].yellow_count > 0);
    assert_eq!(points[1].cycle_count, 0);
    assert_eq!(points[2].red_count, 0);
    assert_eq!(points[2].yellow_count, 0);
    assert_eq!(points[2].cycle_count, 0);

    let report = build_trend_report("TrendProj", points);
    assert!(report.delta_red < 0, "delta_red ska visa förbättring (< 0)");
    assert!(report.delta_cycles < 0, "delta_cycles ska visa färre cirklar (< 0)");

    // Repo helt utan docs/arch.json ska ge tydligt fel
    let empty_repo = TempDirGuard::new("trend_no_arch");
    init_git_repo(empty_repo.path());
    write_utf8(&empty_repo.path().join("README.md"), "# Tomt\n");
    git_commit(empty_repo.path(), "ingen arch");
    let err = collect_git_trend_points(
        empty_repo.path(),
        &empty_repo.path().join("docs/arch.json"),
        4,
    )
    .expect_err("ska ge fel när 0 commits har arch.json");
    assert!(err.message.contains("docs/arch.json"));
}

#[test]
fn collect_git_trend_points_falls_back_to_disk_or_external_arch_on_day_one_read_only() {
    let repo = TempDirGuard::new("trend_day_one_repo");
    let root = repo.path();
    init_git_repo(root);

    write_utf8(&root.join("src/model.py"), "import service\ndef a():\n    return 1\n");
    write_utf8(&root.join("src/service.py"), "import model\ndef b():\n    return 2\n");
    git_commit(root, "commit 1 cirkel och regelbrott");

    write_utf8(&root.join("src/model.py"), "def a():\n    return 1\n");
    write_utf8(&root.join("src/service.py"), "import model\ndef b():\n    return 2\n");
    write_utf8(&root.join("src/orphan.py"), "def extra():\n    return 3\n");
    git_commit(root, "commit 2 gul drift");

    std::fs::remove_file(root.join("src/orphan.py")).expect("remove orphan");
    git_commit(root, "commit 3 helt grönt");

    let arch_json = r#"{
      "schema_version": 1,
      "meta": { "project": "DayOneTrend", "languages": ["python"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren kärna." }
        ]
      },
      "zones": [
        { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [] },
        { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
      ],
      "blocks": [
        { "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/model.py"] },
        { "id": "service", "zone": "app", "status": "active", "tags": ["io"], "summary": "Tjänst", "paths": ["src/service.py"] }
      ]
    }"#;

    let ext_dir = TempDirGuard::new("trend_day_one_ext");
    let ext_arch = ext_dir.path().join("external_arch.json");
    write_utf8(&ext_arch, arch_json);

    let before_ext = snapshot_tree(root);
    let points_ext = collect_git_trend_points(root, &ext_arch, 6)
        .expect("ska falla tillbaka på extern --arch när Git saknar docs/arch.json");
    assert_eq!(before_ext, snapshot_tree(root));
    assert_eq!(points_ext.len(), 3);
    assert_eq!(points_ext[0].subject, "commit 1 cirkel och regelbrott");
    assert_eq!(points_ext[1].subject, "commit 2 gul drift");
    assert_eq!(points_ext[2].subject, "commit 3 helt grönt");
    assert!(points_ext[0].red_count > 0 && points_ext[0].cycle_count > 0);
    assert!(points_ext[1].red_count == 0 && points_ext[1].yellow_count > 0);
    assert_eq!((points_ext[2].red_count, points_ext[2].yellow_count), (0, 0));
    let rep_ext = build_trend_report("DayOneTrend", points_ext);
    assert!(rep_ext.delta_red < 0 && rep_ext.delta_cycles < 0);

    let local_arch = root.join("docs/arch.json");
    write_utf8(&local_arch, arch_json);
    let before_local = snapshot_tree(root);
    let points_local = collect_git_trend_points(root, &local_arch, 6)
        .expect("ska falla tillbaka på ocommittad lokal docs/arch.json");
    assert_eq!(before_local, snapshot_tree(root));
    assert_eq!(points_local.len(), 3);

    let ext_bad = ext_dir.path().join("bad_arch.json");
    write_utf8(&ext_bad, "{ trasig json");
    let bad_err = collect_git_trend_points(root, &ext_bad, 6)
        .expect_err("trasig fallback-arch måste returnera fel");
    assert!(bad_err.message.contains("docs/arch.json"), "{}", bad_err.message);
}

#[test]
fn format_trend_supports_sv_en_json_and_strict_token_budget() {
    let report = build_trend_report(
        "NordArch",
        vec![
            sample_point("aaaa111111", "2026-12-01", "Första mätningen med åäö", (10, 3, 2, 1, 5)),
            sample_point("bbbb222222", "2026-12-05", "Städad arkitektur utan fel", (12, 0, 1, 0, 4)),
        ],
    );

    let sv_out = format_trend(
        &report,
        &FormatOptions { max_tokens: 220, json: false, lang: OutputLang::Sv },
    );
    assert!(sv_out.contains("TREND NordArch (2 commits)"));
    assert!(sv_out.contains("Δ röda:-3"));
    assert!(sv_out.contains("Δ gula:-1"));
    assert!(sv_out.contains("Δ cirklar:-1"));
    assert!(sv_out.contains("Δ filer:+2"));
    assert!(sv_out.contains("2026-12-01 aaaa111 | Filer:10 · Röda:3 · Gula:2 · Cirklar:1 · Kanter:5 |"));
    assert!(sv_out.contains("Första mätningen med åäö"));

    let en_out = format_trend(
        &report,
        &FormatOptions { max_tokens: 220, json: false, lang: OutputLang::En },
    );
    assert!(en_out.contains("TREND NordArch (2 commits)"));
    assert!(en_out.contains("Δ red:-3"));
    assert!(en_out.contains("Δ yellow:-1"));
    assert!(en_out.contains("Δ cycles:-1"));
    assert!(en_out.contains("Δ files:+2"));
    assert!(en_out.contains("2026-12-05 bbbb222 | Files:12 · Red:0 · Yellow:1 · Cycles:0 · Edges:4 |"));

    let json_out = format_trend(
        &report,
        &FormatOptions { max_tokens: 220, json: true, lang: OutputLang::En },
    );
    let parsed: TrendReport = serde_json::from_str(&json_out).expect("giltig TrendReport-JSON");
    assert_eq!(parsed, report);

    let tight = format_trend(
        &report,
        &FormatOptions { max_tokens: 24, json: false, lang: OutputLang::Sv },
    );
    assert!(
        estimate_tokens(&tight) <= 24,
        "tokenbudget bruten: {} tokens i:\n{tight}",
        estimate_tokens(&tight)
    );
}

#[test]
fn render_ui_model_svg_is_valid_escaped_themed_filtered_and_deterministic() {
    let spec = ArchSpec::from_json_str(
        r#"{
          "schema_version": 1,
          "meta": { "project": "Åäö <Kärn & Rör>", "languages": ["python"], "roots": ["src"] },
          "rules": { "max_file_lines": 100, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
          "zones": [
            { "id": "bus", "name": "Grundplatta <Bas>", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "mid", "name": "Mellan & Kärna", "layer": 1, "allowed_deps": ["bus"] },
            { "id": "top", "name": "Yta > UI", "layer": 2, "allowed_deps": ["mid", "bus"] }
          ],
          "blocks": [
            { "id": "schema", "zone": "bus", "status": "active", "tags": ["pure"], "summary": "Schema", "paths": ["src/schema.py"] },
            { "id": "engine", "zone": "mid", "status": "active", "tags": ["pure"], "summary": "Motor", "paths": ["src/engine.py"] },
            { "id": "app", "zone": "top", "status": "active", "tags": ["io"], "summary": "App", "paths": ["src/app.py"] },
            { "id": "ui_view", "zone": "top", "status": "active", "tags": ["io"], "summary": "Vy", "paths": ["src/ui_view.py"] }
          ]
        }"#,
    )
    .unwrap();

    // ui_view -> app -> engine OCH redundant omväg ui_view -> engine
    let files = vec![
        ObservedFile {
            path: "src/schema.py".to_string(),
            language: Some("python".to_string()),
            lines: 20,
            size_bytes: 100,
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/engine.py".to_string(),
            language: Some("python".to_string()),
            lines: 95,
            size_bytes: 500,
            imports: vec!["schema".to_string()],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/app.py".to_string(),
            language: Some("python".to_string()),
            lines: 30,
            size_bytes: 200,
            imports: vec!["engine".to_string()],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/ui_view.py".to_string(),
            language: Some("python".to_string()),
            lines: 120,
            size_bytes: 800,
            imports: vec!["app".to_string(), "engine".to_string()],
            ..ObservedFile::default()
        },
    ];

    let analysis = evaluate_architecture_with_docs(&spec, &files, &[], false).unwrap();
    let model = compute_ui_model(&analysis, None);

    let svg_dark = render_ui_model_svg(&model, "dark", true);
    assert!(svg_dark.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg_dark.ends_with("</svg>"));
    assert!(svg_dark.contains("NordArch · Åäö &lt;Kärn &amp; Rör&gt;"));
    assert!(!svg_dark.contains("<Kärn"), "rå < måste XML-escapas");
    assert!(svg_dark.contains("Grundplatta &lt;Bas&gt;"));
    assert!(svg_dark.contains("L0 ·"));
    assert!(svg_dark.contains("4 filer · 4 klossar"));

    // Determinism: identisk sträng vid upprepade anrop
    assert_eq!(svg_dark, render_ui_model_svg(&model, "dark", true));

    // Alias + alla 7 teman har sina exakta bakgrundsfärger
    assert_eq!(svg_dark, render_ui_model_svg(&model, "obsidian_charcoal", true));
    let svg_pine = render_ui_model_svg(&model, "nordic_pine", true);
    let svg_slate = render_ui_model_svg(&model, "nordic_slate", true);
    let svg_bp = render_ui_model_svg(&model, "nordic_blueprint", true);
    let svg_paper = render_ui_model_svg(&model, "default", true);
    let svg_hc = render_ui_model_svg(&model, "high_contrast", true);
    let svg_cb = render_ui_model_svg(&model, "colorblind", true);

    assert_eq!(svg_paper, render_ui_model_svg(&model, "nordic_paper", true));
    assert!(svg_dark.contains(r##"fill="#111114""##));
    assert!(svg_pine.contains(r##"fill="#0e1210""##));
    assert!(svg_slate.contains(r##"fill="#0b0e14""##));
    assert!(svg_bp.contains(r##"fill="#07101c""##));
    assert!(svg_paper.contains(r##"fill="#f2f0ea""##));
    assert!(svg_hc.contains(r##"fill="#000000""##));
    assert!(svg_cb.contains(r##"stroke="#0072b2""##));
    assert_ne!(svg_dark, svg_pine);
    assert_ne!(svg_dark, svg_paper);

    // hide_detours döljer redundant omvägskant (ui_view -> engine)
    let svg_show_detours = render_ui_model_svg(&model, "dark", false);
    assert!(
        svg_show_detours.contains(r#"data-edge="ui_view-&gt;engine""#),
        "undantagen omvägskant ska synas när hide_detours=false"
    );
    assert!(
        !svg_dark.contains(r#"data-edge="ui_view-&gt;engine""#),
        "redundant omvägskant ska döljas när hide_detours=true"
    );
}

#[test]
fn cli_trend_and_export_svg_work_end_to_end_and_reject_invalid_flags() {
    let repo = TempDirGuard::new("cli_trend_export");
    let root = repo.path();
    init_git_repo(root);
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "CliExport", "languages": ["python"], "roots": ["src"] },
          "rules": { "max_file_lines": 100, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
          "zones": [{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }],
          "blocks": [{ "id": "m", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/m.py"] }]
        }"#,
    );
    write_utf8(&root.join("src/m.py"), "x = 1\n");
    git_commit(root, "Initial grön commit");

    let bin = env!("CARGO_BIN_EXE_nordarch");
    let trend_out = Command::new(bin)
        .args(["trend", "--limit", "3", "--lang", "sv", "--root"])
        .arg(root)
        .output()
        .expect("nordarch trend");
    assert!(trend_out.status.success(), "{}", String::from_utf8_lossy(&trend_out.stderr));
    let trend_txt = String::from_utf8_lossy(&trend_out.stdout);
    assert!(trend_txt.contains("TREND CliExport (1 commits)"), "{trend_txt}");

    let out_svg = root.join("target_map.svg");
    let exp_out = Command::new(bin)
        .args(["export", "--format", "svg", "--theme", "nordic_pine", "--out"])
        .arg(&out_svg)
        .arg("--root")
        .arg(root)
        .output()
        .expect("nordarch export");
    assert!(exp_out.status.success(), "{}", String::from_utf8_lossy(&exp_out.stderr));
    let svg_raw = std::fs::read_to_string(&out_svg).expect("svg-fil skapad");
    assert!(svg_raw.starts_with("<svg ") && svg_raw.ends_with("</svg>") && svg_raw.contains("#0e1210"));

    let bad_fmt = Command::new(bin)
        .args(["export", "--format", "png", "--root"])
        .arg(root)
        .output()
        .expect("nordarch export png");
    assert!(!bad_fmt.status.success());

    let bad_theme = Command::new(bin)
        .args(["export", "--format", "svg", "--theme", "invalid_theme", "--root"])
        .arg(root)
        .output()
        .expect("nordarch export bad theme");
    assert!(!bad_theme.status.success());
}
