use nordarch::schema::ArchSpec;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static TMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn nordarch_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

struct TempRepo {
    dir: PathBuf,
}

impl TempRepo {
    fn new(tag: &str) -> Self {
        let id = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "nordarch_canonical_guard_{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self { dir }
    }

    fn write(&self, rel: &str, content: &str) {
        let full = self.dir.join(rel);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).expect("create parent dirs");
        }
        std::fs::write(&full, content.as_bytes()).expect("write file");
    }

    fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn run_cli(cwd: &Path, args: &[&str], stdin_data: Option<&str>) -> Output {
    let mut cmd = Command::new(nordarch_bin());
    cmd.current_dir(cwd).args(args);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin_data.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn().expect("spawn nordarch");
    if let Some(data) = stdin_data {
        let mut stdin = child.stdin.take().expect("take stdin");
        stdin.write_all(data.as_bytes()).expect("write stdin");
    }
    child.wait_with_output().expect("wait nordarch")
}

fn git(cwd: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_git(cwd: &Path) {
    git(cwd, &["init", "-b", "main"]);
    git(cwd, &["config", "user.email", "test@example.invalid"]);
    git(cwd, &["config", "user.name", "NordArch Test"]);
}

fn base_arch_json(severity: &str, extra_exclude: &str) -> String {
    format!(
        r#"{{
  "schema_version": 1,
  "meta": {{
    "project": "GuardDemo",
    "languages": ["csharp", "rust", "python", "typescript"],
    "roots": ["src"]{extra_exclude}
  }},
  "rules": {{
    "max_file_lines": 600,
    "allow_cycles": false,
    "unmapped_file_mode": "ignore"
  }},
  "zones": [
    {{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }},
    {{ "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }}
  ],
  "blocks": [
    {{
      "id": "parsing",
      "zone": "core",
      "status": "active",
      "summary": "Official parsing block",
      "paths": ["src/core/**"]
    }},
    {{
      "id": "features",
      "zone": "app",
      "status": "active",
      "summary": "Feature code",
      "paths": ["src/app/**"]
    }}
  ],
  "canonical_blocks": [
    {{
      "id": "swedish_number_parser",
      "summary": "Official Swedish/invariant number parser",
      "block": "parsing",
      "owner_paths": ["src/core/NumberParser.cs"],
      "owner_symbols": ["NumberParser"],
      "allow_paths": ["src/app/allowed/**"],
      "forbid_patterns": [
        {{
          "regex": "\\bTryParseSwedishDouble\\s*\\(",
          "strip_comments": true,
          "strip_strings": true
        }}
      ],
      "severity": "{severity}",
      "message": "Reuse NumberParser instead of hand-rolled TryParseSwedishDouble."
    }}
  ]
}}
"#
    )
}

#[test]
fn schema_validates_canonical_blocks_and_rejects_bad_regex_or_block() {
    let valid = base_arch_json("ratchet", "");
    assert!(ArchSpec::from_json_str(&valid).is_ok());

    let bad_rx = valid.replace(r"\\bTryParseSwedishDouble\\s*\\(", "[unclosed");
    let err = ArchSpec::from_json_str(&bad_rx).unwrap_err();
    assert!(err.message.contains("regex"), "unexpected err: {err}");

    let bad_block = valid.replace(r#""block": "parsing""#, r#""block": "nonexistent""#);
    let err2 = ArchSpec::from_json_str(&bad_block).unwrap_err();
    assert!(err2.message.contains("nonexistent"), "unexpected err: {err2}");
}

#[test]
fn guard_file_stdin_enforces_delta_lineshift_strips_comments_and_respects_allow_exclude() {
    let repo = TempRepo::new("file_stdin");
    repo.write("docs/arch.json", &base_arch_json("block", r#", "exclude_paths": ["src/vendor/**"]"#));
    repo.write("src/core/NumberParser.cs", "public static class NumberParser { public static double Parse(string s) => 0; }\n");
    repo.write("src/app/Service.cs", "class Service {\n    double A() => TryParseSwedishDouble(\"1\");\n}\n");

    // 1. Gammal skuld som flyttas ner 3 rader -> exit 0 (0 falsklarm)
    let shifted = "// header 1\n// header 2\n// header 3\nclass Service {\n    double A() => TryParseSwedishDouble(\"1\");\n}\n";
    let out_shift = run_cli(
        repo.path(),
        &["guard", "--file", "src/app/Service.cs", "--stdin", "--json"],
        Some(shifted),
    );
    assert_eq!(out_shift.status.code(), Some(0), "stdout: {}", String::from_utf8_lossy(&out_shift.stdout));
    let json_shift: serde_json::Value = serde_json::from_slice(&out_shift.stdout).unwrap();
    assert_eq!(json_shift["blocked"], false);

    // 2. Kommentar/sträng ger 0 falsklarm
    let commented = "class Service {\n    double A() => TryParseSwedishDouble(\"1\");\n    // TryParseSwedishDouble(\"2\")\n    string msg = \"TryParseSwedishDouble(\\\"3\\\")\";\n}\n";
    let out_comm = run_cli(
        repo.path(),
        &["guard", "--file", "src/app/Service.cs", "--stdin", "--json"],
        Some(commented),
    );
    assert_eq!(out_comm.status.code(), Some(0), "stdout: {}", String::from_utf8_lossy(&out_comm.stdout));

    // 3. Nytillkommen träff (1 -> 2) -> exit 2 med JSON och ägarinfo + rätt nytt radnummer
    let added = "class Service {\n    double A() => TryParseSwedishDouble(\"1\");\n    double B() => TryParseSwedishDouble(\"2\");\n}\n";
    let out_block = run_cli(
        repo.path(),
        &["guard", "--file", "src/app/Service.cs", "--stdin", "--json"],
        Some(added),
    );
    assert_eq!(out_block.status.code(), Some(2), "stdout: {}", String::from_utf8_lossy(&out_block.stdout));
    let json_block: serde_json::Value = serde_json::from_slice(&out_block.stdout).unwrap();
    assert_eq!(json_block["blocked"], true);
    assert_eq!(json_block["violations"][0]["canonical_id"], "swedish_number_parser");
    assert_eq!(json_block["violations"][0]["owner_paths"][0], "src/core/NumberParser.cs");
    assert_eq!(json_block["violations"][0]["owner_symbols"][0], "NumberParser");
    assert_eq!(json_block["violations"][0]["new_lines"][0], 3);

    // 4. owner_paths, allow_paths och meta.exclude_paths -> exit 0
    for ok_path in [
        "src/core/NumberParser.cs",
        "src/app/allowed/Compat.cs",
        "src/vendor/Legacy.cs",
    ] {
        let out_ok = run_cli(
            repo.path(),
            &["guard", "--file", ok_path, "--stdin"],
            Some("var x = TryParseSwedishDouble(\"1\");\n"),
        );
        assert_eq!(out_ok.status.code(), Some(0), "{ok_path} borde tillåtas");
    }
}

#[test]
fn guard_hook_stdin_supports_antigravity_and_claude_protocols() {
    let repo = TempRepo::new("hook_stdin");
    repo.write("docs/arch.json", &base_arch_json("block", ""));
    repo.write("src/core/NumberParser.cs", "public class NumberParser {}\n");
    repo.write("src/app/Calc.cs", "class Calc { double Run() => 1; }\n");

    let abs_calc = repo.path().join("src/app/Calc.cs").to_string_lossy().to_string();
    let ag_bad = serde_json::json!({
        "toolCall": {
            "args": {
                "Path": abs_calc,
                "Target": "double Run() => 1;",
                "Replacement": "double Run() => TryParseSwedishDouble(\"1\");"
            }
        }
    })
    .to_string();
    let out_ag = run_cli(repo.path(), &["guard", "--hook-stdin", "--lang", "sv"], Some(&ag_bad));
    assert_eq!(out_ag.status.code(), Some(0));
    let ag_json: serde_json::Value = serde_json::from_slice(&out_ag.stdout).unwrap();
    assert_eq!(ag_json["decision"], "deny");
    assert!(ag_json["reason"].as_str().unwrap().contains("src/core/NumberParser.cs"));

    let ag_ok = serde_json::json!({
        "toolCall": {
            "args": {
                "Path": abs_calc,
                "Edits": [{
                    "Target": "double Run() => 1;",
                    "Replacement": "// TryParseSwedishDouble(\"x\")\ndouble Run() => NumberParser.Parse(\"1\");"
                }]
            }
        }
    })
    .to_string();
    let out_ag_ok = run_cli(repo.path(), &["guard", "--hook-stdin"], Some(&ag_ok));
    assert_eq!(out_ag_ok.status.code(), Some(0));
    let ag_ok_json: serde_json::Value = serde_json::from_slice(&out_ag_ok.stdout).unwrap();
    assert_eq!(ag_ok_json["decision"], "allow");

    let claude_bad = serde_json::json!({
        "tool_input": {
            "file_path": abs_calc,
            "old_string": "double Run() => 1;",
            "new_string": "double Run() => TryParseSwedishDouble(\"1\");"
        }
    })
    .to_string();
    let out_cl = run_cli(repo.path(), &["guard", "--hook-stdin"], Some(&claude_bad));
    assert_eq!(out_cl.status.code(), Some(2), "stderr: {}", String::from_utf8_lossy(&out_cl.stderr));
    assert!(String::from_utf8_lossy(&out_cl.stderr).contains("NumberParser"));
}

#[test]
fn guard_changed_and_diff_ratchet_work_on_existing_and_new_rules() {
    let repo = TempRepo::new("ratchet_git");
    init_git(repo.path());
    // Dag-1-baslinje på main: ingen canonical_blocks ännu, men gammal skuld finns i Repo.
    let arch_no_cb = r#"{
  "schema_version": 1,
  "meta": { "project": "RatchetDemo", "languages": ["csharp"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "ignore" },
  "zones": [
    { "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] },
    { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
  ],
  "blocks": [
    { "id": "parsing", "zone": "core", "status": "active", "summary": "Parser", "paths": ["src/core/**"] },
    { "id": "features", "zone": "app", "status": "active", "summary": "Features", "paths": ["src/app/**"] }
  ]
}
"#;
    repo.write("docs/arch.json", arch_no_cb);
    repo.write("src/core/NumberParser.cs", "public class NumberParser {}\n");
    repo.write("src/app/Legacy.cs", "class Legacy { double X() => TryParseSwedishDouble(\"1\"); }\n");
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-m", "initial"]);

    // Inför ny ratchet-regel i arbetskopian + flytta gamla träffen nedåt -> check --strict = 0, diff --strict = 0
    repo.write("docs/arch.json", &base_arch_json("ratchet", ""));
    repo.write("src/app/Legacy.cs", "// ny rad 1\n// ny rad 2\nclass Legacy { double X() => TryParseSwedishDouble(\"1\"); }\n");

    let out_chk = run_cli(repo.path(), &["check", "--strict", "--json"], None);
    assert_eq!(out_chk.status.code(), Some(0), "ratchet ska vara gul i check --strict: {}", String::from_utf8_lossy(&out_chk.stdout));
    let chk_json: serde_json::Value = serde_json::from_slice(&out_chk.stdout).unwrap();
    assert!(chk_json["yellow_count"].as_u64().unwrap() >= 1);

    let out_diff_ok = run_cli(repo.path(), &["diff", "--base", "main", "--strict", "--json"], None);
    assert_eq!(out_diff_ok.status.code(), Some(0), "oförändrad gammal skuld ska passera: {}", String::from_utf8_lossy(&out_diff_ok.stdout));

    let out_chg_ok = run_cli(repo.path(), &["guard", "--changed", "--base", "main"], None);
    assert_eq!(out_chg_ok.status.code(), Some(0), "{}", String::from_utf8_lossy(&out_chg_ok.stdout));

    // Lägg till en helt ny fil med brott -> guard --changed = exit 2, diff --strict = exit 1
    repo.write("src/app/NewBad.cs", "class NewBad { double Y() => TryParseSwedishDouble(\"2\"); }\n");
    let out_chg_bad = run_cli(repo.path(), &["guard", "--changed", "--base", "main"], None);
    assert_eq!(out_chg_bad.status.code(), Some(2), "{}", String::from_utf8_lossy(&out_chg_bad.stdout));

    let out_diff_bad = run_cli(repo.path(), &["diff", "--base", "main", "--strict", "--json"], None);
    assert_eq!(out_diff_bad.status.code(), Some(1), "{}", String::from_utf8_lossy(&out_diff_bad.stdout));
    let diff_json: serde_json::Value = serde_json::from_slice(&out_diff_bad.stdout).unwrap();
    assert_eq!(diff_json["canonical_regressions"][0]["canonical_id"], "swedish_number_parser");
    assert_eq!(diff_json["canonical_regressions"][0]["delta"], 1);
}

#[test]
fn check_flags_missing_owner_path_and_symbol_and_find_brief_include_canonical() {
    let repo = TempRepo::new("check_find_brief");
    repo.write("docs/arch.json", &base_arch_json("block", ""));
    repo.write("src/core/NumberParser.cs", "public class RenamedParser {}\n");
    repo.write("src/app/Use.cs", "class Use {}\n");

    let out_chk = run_cli(repo.path(), &["check", "--strict", "--json"], None);
    assert_eq!(out_chk.status.code(), Some(1));
    let chk_json: serde_json::Value = serde_json::from_slice(&out_chk.stdout).unwrap();
    let rules: Vec<&str> = chk_json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"canonical_symbol_missing"), "rules: {rules:?}");

    std::fs::remove_file(repo.path().join("src/core/NumberParser.cs")).unwrap();
    let out_chk2 = run_cli(repo.path(), &["check", "--strict", "--json"], None);
    assert_eq!(out_chk2.status.code(), Some(1));
    let chk2_json: serde_json::Value = serde_json::from_slice(&out_chk2.stdout).unwrap();
    let rules2: Vec<&str> = chk2_json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert!(rules2.contains(&"canonical_owner_missing"), "rules2: {rules2:?}");

    let out_find = run_cli(repo.path(), &["find", "swedish_number_parser", "--json"], None);
    assert_eq!(out_find.status.code(), Some(0));
    let find_json: serde_json::Value = serde_json::from_slice(&out_find.stdout).unwrap();
    assert_eq!(find_json["canonical_matches"][0]["id"], "swedish_number_parser");

    let out_brief = run_cli(repo.path(), &["brief", "parsing", "--lang", "sv"], None);
    assert_eq!(out_brief.status.code(), Some(0));
    let brief_txt = String::from_utf8_lossy(&out_brief.stdout);
    assert!(brief_txt.contains("OFFICIELLA KLOSSAR"), "brief: {brief_txt}");
    assert!(brief_txt.contains("swedish_number_parser"), "brief: {brief_txt}");
}

#[test]
fn setup_hooks_creates_hooks_json_pre_commit_and_updates_agents_md() {
    let repo = TempRepo::new("setup_hooks");
    repo.write("src/lib.rs", "pub fn hello() -> i32 { 1 }\n");

    let dry = run_cli(repo.path(), &["setup", "--hooks", "--lang", "sv"], None);
    assert_eq!(dry.status.code(), Some(0));
    assert!(!repo.path().join(".agents/hooks.json").exists());
    assert!(!repo.path().join(".githooks/pre-commit").exists());

    let write = run_cli(repo.path(), &["setup", "--hooks", "--write", "--lang", "sv"], None);
    assert_eq!(write.status.code(), Some(0), "{}", String::from_utf8_lossy(&write.stderr));

    let hooks_json = std::fs::read_to_string(repo.path().join(".agents/hooks.json")).unwrap();
    assert!(hooks_json.contains("nordarch guard --hook-stdin"), "hooks: {hooks_json}");
    let pre_commit = std::fs::read_to_string(repo.path().join(".githooks/pre-commit")).unwrap();
    assert!(pre_commit.contains("nordarch guard --changed"), "pre-commit: {pre_commit}");
    assert!(pre_commit.contains("nordarch diff --base"), "pre-commit: {pre_commit}");
    let agents_md = std::fs::read_to_string(repo.path().join("AGENTS.md")).unwrap();
    assert!(agents_md.contains("canonical_blocks"), "agents: {agents_md}");
    assert!(agents_md.contains("nordarch guard --changed"), "agents: {agents_md}");
}

#[test]
fn guard_file_stdin_works_across_rust_python_and_typescript() {
    let repo = TempRepo::new("multilang");
    repo.write(
        "docs/arch.json",
        r#"{
  "schema_version": 1,
  "meta": { "project": "PolyGuard", "languages": ["rust", "python", "typescript"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "ignore" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [{ "id": "core", "zone": "core", "status": "active", "summary": "Core", "paths": ["src/**"] }],
  "canonical_blocks": [
    {
      "id": "money_parser",
      "summary": "Official money parser",
      "owner_paths": ["src/money.rs"],
      "owner_symbols": ["parse_money"],
      "forbid_patterns": [{ "regex": "\\braw_parse_money\\s*\\(", "strip_comments": true, "strip_strings": true }],
      "severity": "block",
      "message": "Use parse_money instead."
    }
  ]
}
"#,
    );
    repo.write("src/money.rs", "pub fn parse_money(_s: &str) -> i64 { 0 }\n");

    let cases = [
        ("src/feat.rs", "pub fn f<'a>(s: &'a str) { // raw_parse_money(s)\n let _ = \"raw_parse_money(x)\"; }\n", "pub fn f<'a>(s: &'a str) { let _ = raw_parse_money(s); }\n"),
        ("src/feat.py", "# raw_parse_money(1)\nDOC = '''raw_parse_money(2)'''\nVAL = 1\n", "VAL = raw_parse_money('1')\n"),
        ("src/feat.ts", "// raw_parse_money(1)\nconst s = `hi raw_parse_money(2)`;\n", "export const v = raw_parse_money('1');\n"),
    ];
    for (rel, safe_src, bad_src) in cases {
        let ok = run_cli(repo.path(), &["guard", "--file", rel, "--stdin"], Some(safe_src));
        assert_eq!(ok.status.code(), Some(0), "{rel} safe borde ge 0: {}", String::from_utf8_lossy(&ok.stdout));
        let bad = run_cli(repo.path(), &["guard", "--file", rel, "--stdin"], Some(bad_src));
        assert_eq!(bad.status.code(), Some(2), "{rel} bad borde ge 2: {}", String::from_utf8_lossy(&bad.stdout));
    }
}

#[test]
fn canonical_blocks_in_includes_merge_and_keep_fragment_ownership() {
    use nordarch::storage::{load_arch_spec_in_root, mutate_arch_atomic_in_root};

    let repo = TempRepo::new("includes_owner");
    repo.write(
        "docs/arch.json",
        r#"{
  "schema_version": 1,
  "includes": ["docs/arch.canonical.json"],
  "meta": { "project": "IncDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "ignore" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [{ "id": "core", "zone": "core", "status": "active", "summary": "Core", "paths": ["src/**"] }]
}
"#,
    );
    repo.write(
        "docs/arch.canonical.json",
        r#"{
  "schema_version": 1,
  "canonical_blocks": [
    {
      "id": "pdf_writer",
      "summary": "Official PDF writer",
      "owner_paths": ["src/pdf.rs"],
      "owner_symbols": ["write_pdf"],
      "forbid_patterns": [{ "regex": "\\bRawPdf\\s*\\(" }]
    }
  ]
}
"#,
    );
    let arch_path = repo.path().join("docs/arch.json");
    let loaded = load_arch_spec_in_root(repo.path(), &arch_path).unwrap();
    assert_eq!(loaded.canonical_blocks.len(), 1);
    assert_eq!(loaded.canonical_blocks[0].id, "pdf_writer");

    mutate_arch_atomic_in_root(repo.path(), &arch_path, |spec| {
        let mut next = spec.clone();
        next.rules.allow_unused.push("unused_sym".to_string());
        Ok((next, ()))
    })
    .unwrap();

    let root_raw = std::fs::read_to_string(&arch_path).unwrap();
    let frag_raw = std::fs::read_to_string(repo.path().join("docs/arch.canonical.json")).unwrap();
    assert!(!root_raw.contains("pdf_writer"), "root ska inte få fragmentets canonical_block: {root_raw}");
    assert!(frag_raw.contains("pdf_writer"), "fragment ska behålla sin canonical_block: {frag_raw}");
}

#[test]
fn hook_stdin_handles_windows_crlf_without_false_deny_and_diff_syncs_tightened_rules_and_patterns() {
    // 1. CRLF-fil på disk + LF-target i Antigravity hook -> 0 falsk deny på gammal skuld
    let repo_crlf = TempRepo::new("crlf_hook");
    repo_crlf.write("docs/arch.json", &base_arch_json("ratchet", ""));
    repo_crlf.write("src/core/NumberParser.cs", "public class NumberParser {}\r\n");
    repo_crlf.write(
        "src/app/Win.cs",
        "class Win {\r\n    double A() => TryParseSwedishDouble(\"1\");\r\n    int B() => 1;\r\n}\r\n",
    );
    let abs_win = repo_crlf.path().join("src/app/Win.cs").to_string_lossy().to_string();
    let crlf_ok = serde_json::json!({
        "toolCall": {
            "args": {
                "Path": abs_win,
                "Target": "    double A() => TryParseSwedishDouble(\"1\");\n    int B() => 1;",
                "Replacement": "    double A() => TryParseSwedishDouble(\"1\");\n    int B() => 2;"
            }
        }
    })
    .to_string();
    let out_ok = run_cli(repo_crlf.path(), &["guard", "--hook-stdin"], Some(&crlf_ok));
    assert_eq!(out_ok.status.code(), Some(0));
    let j_ok: serde_json::Value = serde_json::from_slice(&out_ok.stdout).unwrap();
    assert_eq!(j_ok["decision"], "allow", "CRLF-edit borde tillåtas: {j_ok}");

    // 2. Skärpt regel (extra forbid_pattern under samma id) + byte mönster 0 -> mönster 1 i diff --strict
    let repo = TempRepo::new("tighten_and_swap");
    init_git(repo.path());
    repo.write("docs/arch.json", &base_arch_json("ratchet", ""));
    repo.write("src/core/NumberParser.cs", "public class NumberParser {}\n");
    repo.write(
        "src/app/Mixed.cs",
        "class Mixed {\n    double A() => TryParseSwedishDouble(\"1\");\n    double B() => LegacyParseNum(\"2\");\n}\n",
    );
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-m", "base"]);

    let tightened = base_arch_json("ratchet", "").replace(
        r#"{
          "regex": "\\bTryParseSwedishDouble\\s*\\(",
          "strip_comments": true,
          "strip_strings": true
        }"#,
        r#"{
          "regex": "\\bTryParseSwedishDouble\\s*\\(",
          "strip_comments": true,
          "strip_strings": true
        },
        {
          "regex": "\\bLegacyParseNum\\s*\\(",
          "strip_comments": true,
          "strip_strings": true
        }"#,
    );
    repo.write("docs/arch.json", &tightened);
    let out_tight_ok = run_cli(repo.path(), &["diff", "--base", "main", "--strict", "--json"], None);
    assert_eq!(
        out_tight_ok.status.code(),
        Some(0),
        "skärpt regel på oförändrad skuld ska ge exit 0: {}",
        String::from_utf8_lossy(&out_tight_ok.stdout)
    );

    // Byt 1 träff av mönster 0 mot 1 ny träff av mönster 1 -> måste ge exit 1 (regression +1)!
    repo.write(
        "src/app/Mixed.cs",
        "class Mixed {\n    double B() => LegacyParseNum(\"2\");\n    double C() => LegacyParseNum(\"3\");\n}\n",
    );
    let out_swap = run_cli(repo.path(), &["diff", "--base", "main", "--strict", "--json"], None);
    assert_eq!(
        out_swap.status.code(),
        Some(1),
        "byte mönster 0 -> mönster 1 ska stoppas av spärrhjulet: {}",
        String::from_utf8_lossy(&out_swap.stdout)
    );
    let swap_json: serde_json::Value = serde_json::from_slice(&out_swap.stdout).unwrap();
    assert_eq!(swap_json["canonical_regressions"][0]["delta"], 1);
}
