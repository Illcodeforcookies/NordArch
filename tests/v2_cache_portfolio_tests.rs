mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::analyzer::{build_portfolio_project_card, evaluate_architecture_full};
use nordarch::schema::{
    ArchSpec, MissionSpec, ObservedDoc, ObservedSnapshot, OBSERVED_SCANNER_VERSION,
};
use nordarch::storage::{
    collect_git_trend_points, collect_portfolio_report, load_arch_spec, load_git_baseline,
    load_git_baseline_cached, load_or_scan_project, write_observed_cache_atomic, RecentProject,
};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn git_ok(root: &Path, args: &[&str]) -> String {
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
        .expect("git command failed to spawn");
    assert!(
        out.status.success(),
        "git {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn init_temp_git_repo(root: &Path) {
    git_ok(root, &["init"]);
    git_ok(root, &["config", "user.name", "NordArch Test"]);
    git_ok(root, &["config", "user.email", "test@nordarch.local"]);
}

fn commit_all(root: &Path, message: &str) -> String {
    git_ok(root, &["add", "-A"]);
    git_ok(root, &["commit", "-m", message]);
    git_ok(root, &["rev-parse", "HEAD"])
}

fn make_rust_arch(project: &str, max_file_lines: usize) -> String {
    format!(
        r#"{{
  "schema_version": 1,
  "meta": {{
    "project": "{project}",
    "languages": ["rust"],
    "roots": ["src"]
  }},
  "rules": {{
    "max_file_lines": {max_file_lines},
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine"
  }},
  "zones": [
    {{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }},
    {{ "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }}
  ],
  "blocks": [
    {{
      "id": "core_mod",
      "zone": "core",
      "status": "active",
      "tags": ["pure"],
      "summary": "Core calculations",
      "paths": ["src/core/*.rs"]
    }},
    {{
      "id": "app_mod",
      "zone": "app",
      "status": "active",
      "tags": ["io"],
      "summary": "App layer",
      "paths": ["src/app/*.rs"]
    }}
  ]
}}"#
    )
}

fn populate_large_rust_repo(root: &Path, file_count: usize) {
    write_utf8(&root.join("docs/arch.json"), &make_rust_arch("CacheDemo", 600));
    let mut app_body = String::new();
    for i in 0..file_count {
        let mut content = format!("pub fn compute_{i}(x: i32) -> i32 {{\n");
        for j in 0..15 {
            content.push_str(&format!("    let v_{j} = x.wrapping_add({j});\n"));
        }
        content.push_str("    v_14\n}\n");
        write_utf8(&root.join(format!("src/core/m{i:02}.rs")), &content);
        app_body.push_str(&format!(
            "#[path = \"../core/m{i:02}.rs\"]\nmod m{i:02};\n"
        ));
    }
    app_body.push_str("pub fn run_all(x: i32) -> i32 {\n    m00::compute_0(x)\n}\n");
    write_utf8(&root.join("src/app/entry.rs"), &app_body);
}

fn list_cache_json_files(dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json") {
                p.file_name().and_then(|n| n.to_str()).map(str::to_string)
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names
}

#[test]
fn git_baseline_cache_none_is_strictly_read_only_and_matches_uncached() {
    let tmp = TempDirGuard::new("v2_git_cache_ro");
    let root = tmp.path();
    init_temp_git_repo(root);
    populate_large_rust_repo(root, 6);
    commit_all(root, "initial");

    let arch_path = root.join("docs/arch.json");
    let before = snapshot_tree(root);

    let (ref_plain, spec_plain, snap_plain) =
        load_git_baseline(root, &arch_path, "HEAD").expect("uncached baseline");
    let (ref_cached_none, spec_cached_none, snap_cached_none) =
        load_git_baseline_cached(root, &arch_path, "HEAD", None).expect("cached none baseline");

    assert_eq!(ref_plain, ref_cached_none);
    assert_eq!(spec_plain, spec_cached_none);
    assert_eq!(snap_plain, snap_cached_none);

    let trend = collect_git_trend_points(root, &arch_path, 5).expect("trend read-only");
    assert_eq!(trend.len(), 1);

    let after = snapshot_tree(root);
    assert_eq!(before, after, "cache_dir: None och trend får inte skapa några filer");
    assert!(!root.join(".nordarch").exists());
}

#[test]
fn git_baseline_cache_hits_faster_and_rekeys_on_arch_change_and_scanner_version() {
    let tmp = TempDirGuard::new("v2_git_cache_hit");
    let root = tmp.path();
    init_temp_git_repo(root);
    populate_large_rust_repo(root, 40);
    write_utf8(&root.join("docs/arch_alt.json"), &make_rust_arch("CacheDemo", 500));
    let sha = commit_all(root, "initial with 40 files").to_ascii_lowercase();

    let arch_path = root.join("docs/arch.json");
    let cache_dir = root.join(".nordarch/git_cache");

    let t_miss = Instant::now();
    let (r1, s1, snap1) =
        load_git_baseline_cached(root, &arch_path, "HEAD", Some(&cache_dir)).expect("cache miss");
    let miss_dur = t_miss.elapsed();

    let files_after_miss = list_cache_json_files(&cache_dir);
    assert_eq!(files_after_miss.len(), 1);
    let first_name = files_after_miss[0].clone();
    assert!(
        first_name.starts_with(&format!("{sha}_")),
        "cachefil ska börja med 40-teckens SHA: {first_name}"
    );
    assert_eq!(first_name.len(), 40 + 1 + 16 + 5);

    // Deterministiskt cache-träff-bevis: lägg till en markör i cachefilen (finns ej i Git)
    // och verifiera att load_git_baseline_cached returnerar markören utan att skanna om Git.
    let cache_file = cache_dir.join(&first_name);
    let mut marked: ObservedSnapshot =
        serde_json::from_str(&std::fs::read_to_string(&cache_file).unwrap()).unwrap();
    marked.docs.push(ObservedDoc {
        path: "__cache_hit_marker__".to_string(),
        exists: true,
        ..ObservedDoc::default()
    });
    write_observed_cache_atomic(&cache_file, &marked).unwrap();

    let t_hit = Instant::now();
    let (r2, s2, snap2) =
        load_git_baseline_cached(root, &arch_path, "HEAD", Some(&cache_dir)).expect("cache hit");
    let hit_dur = t_hit.elapsed();

    assert_eq!(r1, r2);
    assert_eq!(s1, s2);
    assert!(
        snap2.docs.iter().any(|d| d.path == "__cache_hit_marker__"),
        "2:a anropet ska läsa från cachefilen och inte skanna om Git"
    );
    assert_eq!(snap2.files, snap1.files);
    let speedup = miss_dur.as_secs_f64() / hit_dur.as_secs_f64().max(1e-9);
    eprintln!(
        "git_cache timing: miss={:.2}ms hit={:.2}ms speedup={:.2}x",
        miss_dur.as_secs_f64() * 1000.0,
        hit_dur.as_secs_f64() * 1000.0,
        speedup
    );
    // Återställ ren cachepost före efterföljande alt-arch/stale/trend-kontroller.
    write_observed_cache_atomic(&cache_file, &snap1).unwrap();

    // Olika arch.json på samma commit-SHA ska ge ny FNV-1a-hash och ny cachefil.
    let (_, alt_spec, alt_snap) = load_git_baseline_cached(
        root,
        &root.join("docs/arch_alt.json"),
        "HEAD",
        Some(&cache_dir),
    )
    .expect("alt arch cache miss");
    assert_eq!(alt_spec.rules.max_file_lines, 500);
    assert_eq!(alt_snap.files.len(), snap1.files.len());
    let files_after_alt = list_cache_json_files(&cache_dir);
    assert_eq!(files_after_alt.len(), 2);
    assert!(files_after_alt.iter().all(|n| n.starts_with(&format!("{sha}_"))));

    // Gammal scanner_version ska ignoreras och skrivas över atomiskt.
    let mut stale: ObservedSnapshot =
        serde_json::from_str(&std::fs::read_to_string(&cache_file).unwrap()).unwrap();
    stale.scanner_version = OBSERVED_SCANNER_VERSION.saturating_sub(1);
    stale.files.clear();
    write_observed_cache_atomic(&cache_file, &stale).unwrap();

    let (_, _, refreshed) =
        load_git_baseline_cached(root, &arch_path, "HEAD", Some(&cache_dir)).expect("refresh");
    assert_eq!(refreshed, snap1);
    let rewritten: ObservedSnapshot =
        serde_json::from_str(&std::fs::read_to_string(&cache_file).unwrap()).unwrap();
    assert_eq!(rewritten.scanner_version, OBSERVED_SCANNER_VERSION);
    assert_eq!(rewritten.files.len(), snap1.files.len());

    // trend ska fungera och läsa från befintlig .nordarch/git_cache utan att skapa nya filer.
    let before_trend = snapshot_tree(root);
    let pts = collect_git_trend_points(root, &arch_path, 5).expect("trend with prewarmed cache");
    assert_eq!(pts.len(), 1);
    assert_eq!(snapshot_tree(root), before_trend);
}

#[test]
fn git_baseline_cache_prunes_oldest_files_to_max_ten() {
    let tmp = TempDirGuard::new("v2_git_cache_prune");
    let root = tmp.path();
    init_temp_git_repo(root);
    write_utf8(&root.join("docs/arch.json"), &make_rust_arch("PruneDemo", 600));
    write_utf8(&root.join("docs/arch_alt.json"), &make_rust_arch("PruneDemo", 500));
    write_utf8(&root.join("src/core/item.rs"), "pub fn step() -> i32 { 1 }\n");
    let sha = commit_all(root, "initial").to_ascii_lowercase();
    let arch_path = root.join("docs/arch.json");
    let alt_arch_path = root.join("docs/arch_alt.json");
    let cache_dir = root.join(".nordarch/git_cache");
    std::fs::create_dir_all(&cache_dir).unwrap();

    // Förskapa 10 giltigt namngivna syntetiska cachefiler (0..10) med stigande mtime.
    for i in 0..10u32 {
        let synthetic_name = format!("{i:040x}_1111111111111111.json");
        write_utf8(&cache_dir.join(synthetic_name), "{}\n");
        std::thread::sleep(std::time::Duration::from_millis(15));
    }

    // 2 riktiga cache-skrivningar triggar rensning från 12 -> 10 filer.
    load_git_baseline_cached(root, &arch_path, "HEAD", Some(&cache_dir)).expect("cache write 1");
    std::thread::sleep(std::time::Duration::from_millis(20));
    load_git_baseline_cached(root, &alt_arch_path, "HEAD", Some(&cache_dir))
        .expect("cache write 2");

    let kept = list_cache_json_files(&cache_dir);
    assert_eq!(kept.len(), 10, "max 10 cachefiler ska sparas: {kept:?}");
    let oldest_0 = format!("{:040x}_1111111111111111.json", 0);
    let oldest_1 = format!("{:040x}_1111111111111111.json", 1);
    assert!(
        !kept.contains(&oldest_0) && !kept.contains(&oldest_1),
        "de 2 äldsta cachefilerna ska ha städats bort: {kept:?}"
    );
    let new_for_sha = kept
        .iter()
        .filter(|n| n.starts_with(&format!("{sha}_")))
        .count();
    assert_eq!(
        new_for_sha, 2,
        "båda de senaste commit-cacherna ska vara kvar: {kept:?}"
    );
}

fn write_cached_project(root: &Path, name: &str, arch_json: &str) -> ObservedSnapshot {
    write_utf8(&root.join("docs/arch.json"), arch_json);
    let spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, Some(&root.join(".nordarch/observed.json")))
        .unwrap();
    assert_eq!(spec.meta.project, name);
    snap
}

#[test]
fn portfolio_report_reads_cache_only_and_reports_health_proposals_missions_and_errors() {
    let tmp = TempDirGuard::new("v2_portfolio");
    let base = tmp.path();

    // 1. Okachat projekt (har källkod + arch.json men ingen .nordarch/observed.json).
    let uncached = base.join("uncached_app");
    write_utf8(&uncached.join("docs/arch.json"), &make_rust_arch("UncachedApp", 600));
    write_utf8(&uncached.join("src/core/a.rs"), "pub fn a() -> i32 { 1 }\n");
    write_utf8(&uncached.join(".nordarch/proposals/p1.json"), "{}\n");
    write_utf8(&uncached.join(".nordarch/proposals/p2.json"), "{}\n");
    write_utf8(&uncached.join(".nordarch/proposals/ignore.txt"), "not json\n");
    let mission = MissionSpec {
        schema_version: 1,
        id: "fix-core-boundaries".to_string(),
        title: "Städa kärnkanter".to_string(),
        allowed_blocks: vec!["core_mod".to_string()],
        allowed_paths: Vec::new(),
        forbid_breaking_contracts: true,
        forbid_new_red: true,
        forbid_new_edges_out: false,
        base_ref: None,
    };
    write_utf8(
        &uncached.join(".nordarch/mission.json"),
        &mission.to_canonical_json().unwrap(),
    );
    let uncached_before = snapshot_tree(&uncached);

    // 2. Cachat rött projekt (core_mod bryter zonregel mot app_mod).
    let red_proj = base.join("red_app");
    write_utf8(&red_proj.join("src/core/bad.rs"), "use crate::app::helper;\npub fn x() {}\n");
    write_utf8(&red_proj.join("src/core/extra.rs"), "pub fn y() {}\n");
    write_utf8(&red_proj.join("src/app/helper.rs"), "pub fn h() {}\n");
    // Ge core_mod en förbjuden tagg-beroende-överträdelse genom att importera app_mod-fil.
    let red_arch = r#"{
  "schema_version": 1,
  "meta": { "project": "RedApp", "languages": ["rust"], "roots": ["src"] },
  "rules": {
    "max_file_lines": 10,
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine"
  },
  "zones": [
    { "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] },
    { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
  ],
  "blocks": [
    { "id": "big_red", "zone": "core", "status": "active", "summary": "Over limit", "paths": ["src/core/*.rs"] },
    { "id": "small_yellow", "zone": "app", "status": "active", "summary": "Near limit", "paths": ["src/app/*.rs"] }
  ]
}"#;
    write_utf8(
        &red_proj.join("src/core/bad.rs"),
        &(0..12).map(|i| format!("pub fn f{i}() -> i32 {{ {i} }}\n")).collect::<String>(),
    );
    write_utf8(
        &red_proj.join("src/app/helper.rs"),
        &(0..9).map(|i| format!("pub fn g{i}() -> i32 {{ {i} }}\n")).collect::<String>(),
    );
    write_cached_project(&red_proj, "RedApp", red_arch);
    write_utf8(
        &red_proj.join(".nordarch/mission.json"),
        r#"{ "schema_version": 1, "title": "Endast titel-uppdrag" }"#,
    );

    // 3. Cachat grönt projekt.
    let green_proj = base.join("green_app");
    write_utf8(&green_proj.join("src/core/ok.rs"), "pub fn ok() -> i32 { 42 }\n");
    write_cached_project(&green_proj, "GreenApp", &make_rust_arch("GreenApp", 600));

    // 4. Stale scanner_version -> ska behandlas som okachat (aldrig skannas).
    let stale_proj = base.join("stale_app");
    write_utf8(&stale_proj.join("src/core/ok.rs"), "pub fn ok() -> i32 { 7 }\n");
    let mut stale_snap = write_cached_project(&stale_proj, "StaleApp", &make_rust_arch("StaleApp", 600));
    stale_snap.scanner_version = OBSERVED_SCANNER_VERSION.saturating_sub(1);
    write_observed_cache_atomic(&stale_proj.join(".nordarch/observed.json"), &stale_snap).unwrap();

    // 5. Trasigt projekt (ogiltig JSON i docs/arch.json) och saknad mapp.
    let broken_proj = base.join("broken_app");
    write_utf8(&broken_proj.join("docs/arch.json"), "{ trasig json");
    let missing_proj = base.join("does_not_exist");

    let projects = vec![
        RecentProject { name: "UncachedApp".into(), root: uncached.to_string_lossy().into() },
        RecentProject { name: "RedApp".into(), root: red_proj.to_string_lossy().into() },
        RecentProject { name: "GreenApp".into(), root: green_proj.to_string_lossy().into() },
        RecentProject { name: "StaleApp".into(), root: stale_proj.to_string_lossy().into() },
        RecentProject { name: "BrokenApp".into(), root: broken_proj.to_string_lossy().into() },
        RecentProject { name: "MissingApp".into(), root: missing_proj.to_string_lossy().into() },
        // Dubblett med annan slash-form ska dedupliceras bort.
        RecentProject {
            name: "RedAppDup".into(),
            root: red_proj.to_string_lossy().replace('\\', "/"),
        },
    ];

    let report = collect_portfolio_report(&red_proj, &projects);
    assert_eq!(report.projects.len(), 6);
    assert_eq!(snapshot_tree(&uncached), uncached_before, "okachat projekt får aldrig röras");

    let c_uncached = &report.projects[0];
    assert!(!c_uncached.cached);
    assert_eq!(c_uncached.health, "unknown");
    assert_eq!(c_uncached.file_count, 0);
    assert_eq!(c_uncached.block_count, 2);
    assert_eq!(c_uncached.pending_proposals, 2);
    assert_eq!(c_uncached.active_mission.as_deref(), Some("fix-core-boundaries"));
    assert!(c_uncached.error.is_none());
    assert!(!c_uncached.is_current);

    let c_red = &report.projects[1];
    assert!(c_red.is_current);
    assert!(c_red.cached);
    assert_eq!(c_red.health, "red");
    assert_eq!(c_red.red_count, 1);
    assert_eq!(c_red.yellow_count, 1);
    assert_eq!(c_red.top_risk_block.as_deref(), Some("big_red"));
    assert_eq!(c_red.active_mission.as_deref(), Some("Endast titel-uppdrag"));
    assert!(c_red.error.is_none());

    let c_green = &report.projects[2];
    assert!(c_green.cached);
    assert_eq!(c_green.health, "green");
    assert_eq!(c_green.red_count, 0);
    assert_eq!(c_green.yellow_count, 0);
    assert!(c_green.top_risk_block.is_none());
    assert!(c_green.active_mission.is_none());

    let c_stale = &report.projects[3];
    assert!(!c_stale.cached);
    assert_eq!(c_stale.health, "unknown");
    assert_eq!(c_stale.file_count, 0);

    let c_broken = &report.projects[4];
    assert!(!c_broken.cached);
    assert_eq!(c_broken.health, "unknown");
    assert!(c_broken.error.is_some());

    let c_missing = &report.projects[5];
    assert!(!c_missing.cached);
    assert_eq!(c_missing.health, "unknown");
    assert!(c_missing.error.is_some());
}

#[test]
fn portfolio_card_tiebreaks_top_risk_block_by_file_count_then_id() {
    let spec = ArchSpec::from_json_str(
        r#"{
  "schema_version": 1,
  "meta": { "project": "TieDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 10, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "small_blk", "zone": "core", "status": "active", "summary": "Small", "paths": ["src/small/*.rs"] },
    { "id": "wide_blk", "zone": "core", "status": "active", "summary": "Wide", "paths": ["src/wide/*.rs"] }
  ]
}"#,
    )
    .unwrap();
    let over: String = (0..12).map(|i| format!("pub fn f{i}() {{}}\n")).collect();
    let tmp = TempDirGuard::new("v2_portfolio_tie");
    write_utf8(&tmp.path().join("src/small/a.rs"), &over);
    write_utf8(&tmp.path().join("src/wide/a.rs"), &over);
    write_utf8(&tmp.path().join("src/wide/b.rs"), "pub fn extra() {}\n");

    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();
    assert_eq!(analysis.report.red_count, 2);

    let card = build_portfolio_project_card(
        "TieDemo",
        "tmp",
        false,
        &spec,
        Some(&snap),
        3,
        None,
    );
    assert_eq!(card.health, "red");
    assert_eq!(card.red_count, 2);
    assert_eq!(card.pending_proposals, 3);
    assert_eq!(card.top_risk_block.as_deref(), Some("wide_blk"));
}
