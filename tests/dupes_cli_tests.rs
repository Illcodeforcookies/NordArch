use nordarch::analyzer::{
    apply_allow_duplicate_pair_toggle, compute_dupes_report, compute_review_report,
    evaluate_architecture_full, DupesOptions, ReviewVerdict, DEFAULT_DUPE_STRICT_THRESHOLD_PCT,
    DEFAULT_DUPE_THRESHOLD_PCT,
};
use nordarch::scanner_cs::scan_csharp_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::schema::{
    normalize_allow_duplicate_pair_key, ArchIncludeSpec, ArchSpec, BlockSpec, BlockStatus,
    MetaSpec, ObservedFile, RulesSpec, ScanResult, UnmappedFileMode, ZoneSpec,
};
use nordarch::storage::{load_arch_spec_in_root, mutate_arch_atomic_in_root};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let base = std::env::temp_dir().join(format!(
        "nordarch_dupes_cli_{label}_{}_{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn nordarch_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_nordarch"))
}

fn to_observed(res: ScanResult, lines: usize) -> ObservedFile {
    ObservedFile {
        path: res.path,
        lines,
        block_id: None,
        language: Some(res.language),
        size_bytes: 0,
        mtime_ns: 0,
        imports: res.imports,
        reexports: res.reexports,
        modules: res.modules,
        symbols: res.symbols,
        contracts: res.contracts,
        functions: res.functions,
        refs: res.refs,
        state_signals: res.state_signals,
        canonical_hits: Vec::new(),
        ignored_test_items: res.ignored_test_items,
        parse_error: None,
    }
}

fn two_block_spec() -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        includes: vec![],
        meta: MetaSpec {
            project: "DupesDemo".into(),
            languages: vec!["rust".into()],
            roots: vec!["src".into()],
            exclude_paths: vec![],
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: vec![],
            rejected_paths: vec![],
            allow_duplicate_symbols: vec![],
            allow_duplicate_pairs: vec![],
            allow_unused: vec![],
            ignored_cycles: vec![],
            sql_allowed_tags: vec![],
            forbid_pure_implicit_state: false,
        },
        zones: vec![
            ZoneSpec {
                id: "core".into(),
                name: "Core".into(),
                layer: 0,
                allowed_deps: vec![],
                display: None,
            },
            ZoneSpec {
                id: "app".into(),
                name: "App".into(),
                layer: 1,
                allowed_deps: vec!["core".into()],
                display: None,
            },
        ],
        blocks: vec![
            BlockSpec {
                id: "billing".into(),
                zone: "core".into(),
                status: BlockStatus::Active,
                tags: vec![],
                summary: "Billing".into(),
                paths: vec!["src/billing/*".into()],
                facade: None,
                symbols: vec![],
            },
            BlockSpec {
                id: "orders".into(),
                zone: "app".into(),
                status: BlockStatus::Active,
                tags: vec![],
                summary: "Orders".into(),
                paths: vec!["src/orders/*".into()],
                facade: None,
                symbols: vec![],
            },
        ],
        flows: vec![],
        matrices: vec![],
        docs: vec![],
        canonical_blocks: vec![],
    }
}

fn default_opts() -> DupesOptions<'static> {
    DupesOptions {
        threshold_pct: DEFAULT_DUPE_THRESHOLD_PCT,
        strict_threshold_pct: DEFAULT_DUPE_STRICT_THRESHOLD_PCT,
        zone_filter: None,
        target_files: None,
        baseline_unchanged: None,
        limit: 25,
    }
}

fn run_git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git command");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn cli_file_base_strict_allow_restore_includes_and_review_integration() {
    let dir = temp_dir("e2e");
    let docs = dir.join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    std::fs::create_dir_all(dir.join("src/billing")).unwrap();
    std::fs::create_dir_all(dir.join("src/orders")).unwrap();

    let mut root_spec = two_block_spec();
    root_spec.includes = vec!["docs/arch_extra.json".into()];
    let frag = ArchIncludeSpec {
        schema_version: 1,
        ..ArchIncludeSpec::default()
    };
    std::fs::write(
        docs.join("arch.json"),
        root_spec.to_canonical_json_unchecked().unwrap(),
    )
    .unwrap();
    std::fs::write(docs.join("arch_extra.json"), frag.to_canonical_json().unwrap()).unwrap();

    let fn_a = r#"
pub fn calc_invoice(items: &[i64], tax: i64) -> i64 {
    let mut sum = 0;
    for value in items {
        if *value > 0 {
            sum += (*value) * 2 + 1;
        } else {
            sum -= 3;
        }
    }
    if sum > 100 {
        return sum + tax;
    }
    sum
}
"#;
    let fn_b = r#"
pub fn compute_total(rows: &[i64], fee: i64) -> i64 {
    let mut acc = 1;
    for entry in rows {
        if *entry > 0 {
            acc += (*entry) * 2 + 1;
        } else {
            acc -= 3;
        }
    }
    if acc > 100 {
        return acc + fee;
    }
    acc
}
"#;
    std::fs::write(dir.join("src/billing/a.rs"), fn_a).unwrap();
    std::fs::write(dir.join("src/billing/a2.rs"), fn_b).unwrap();

    run_git(&dir, &["init", "-b", "main"]);
    run_git(&dir, &["config", "user.email", "test@example.com"]);
    run_git(&dir, &["config", "user.name", "Tester"]);
    run_git(&dir, &["add", "."]);
    run_git(&dir, &["commit", "-m", "base"]);

    // Lägg till en ny klon i src/orders/b.rs efter bascommit
    std::fs::write(dir.join("src/orders/b.rs"), fn_b).unwrap();

    // 1. Standard dupes ger exit 0 även med träffar
    let bin = nordarch_bin();
    let out_def = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "--base", "main", "--lang", "sv"])
        .output()
        .unwrap();
    assert!(out_def.status.success(), "dupes default ska ge exit 0: {:?}", out_def);
    let txt_def = String::from_utf8_lossy(&out_def.stdout);
    assert!(txt_def.contains("src/orders/b.rs"), "saknade ny klon i --base: {txt_def}");
    assert!(
        !txt_def.contains("src/billing/a2.rs:2 compute_total (kloss: billing) ≈"),
        "gammal klon ska inte vara source i --base: {txt_def}"
    );

    // 2. --strict ger exit 1
    let out_strict = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "--base", "main", "--strict", "--json"])
        .output()
        .unwrap();
    assert_eq!(out_strict.status.code(), Some(1), "strict ska ge exit 1");
    let rep_json: serde_json::Value = serde_json::from_slice(&out_strict.stdout).unwrap();
    let allow_key = rep_json["pairs"][0]["allow_key"].as_str().unwrap().to_string();

    // 3. Explicit --threshold respekteras även i --strict-läge
    let out_thresh = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "--file", "src/orders/b.rs", "--threshold", "0.75", "--strict", "--json"])
        .output()
        .unwrap();
    assert_eq!(out_thresh.status.code(), Some(1));
    let t_json: serde_json::Value = serde_json::from_slice(&out_thresh.stdout).unwrap();
    assert_eq!(t_json["threshold_pct"].as_u64(), Some(75));
    assert_eq!(t_json["strict_threshold_pct"].as_u64(), Some(75));

    // 4. --file kontrollerar bara målfilen
    let out_file = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "--file", "src/orders/b.rs", "--strict"])
        .output()
        .unwrap();
    assert_eq!(out_file.status.code(), Some(1));

    // 5. review --base main --strict inkluderar mjuk duplicate_warnings utan Block
    let out_rev = Command::new(&bin)
        .current_dir(&dir)
        .args(["review", "--base", "main", "--strict", "--json"])
        .output()
        .unwrap();
    assert!(out_rev.status.success(), "dupes i review ska ge Warn (exit 0), aldrig Block");
    let rev_json: serde_json::Value = serde_json::from_slice(&out_rev.stdout).unwrap();
    assert!(!rev_json["duplicate_warnings"].as_array().unwrap().is_empty());
    assert_eq!(rev_json["verdict"].as_str(), Some("warn"));

    // 6. allow + kanonisk omvänd ordning + restore + includes-ägarskap
    let all_allow_keys: Vec<String> = rep_json["pairs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["allow_key"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(all_allow_keys.len(), 2, "b.rs matchar både a.rs och a2.rs: {all_allow_keys:?}");

    let reversed_key = {
        let (a, b) = allow_key.split_once(" <-> ").unwrap();
        format!("{b} <-> {a}")
    };
    assert_eq!(
        normalize_allow_duplicate_pair_key(&reversed_key),
        Some(allow_key.clone())
    );
    let out_allow = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "allow", &reversed_key])
        .output()
        .unwrap();
    assert!(out_allow.status.success());
    let loaded = load_arch_spec_in_root(&dir, &docs.join("arch.json")).unwrap();
    assert!(loaded.rules.allow_duplicate_pairs.contains(&allow_key));

    // Med bara första paret undantaget ska allowed_skipped == 1 och bara det andra paret vara kvar
    let out_partial = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "--file", "src/orders/b.rs", "--json"])
        .output()
        .unwrap();
    assert!(out_partial.status.success());
    let partial_json: serde_json::Value = serde_json::from_slice(&out_partial.stdout).unwrap();
    assert_eq!(partial_json["allowed_skipped"].as_u64(), Some(1));
    assert_eq!(partial_json["total_matches"].as_u64(), Some(1));

    // Undanta även det andra paret så --file --strict går rent (exit 0)
    let out_allow2 = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "allow", &all_allow_keys[1]])
        .output()
        .unwrap();
    assert!(out_allow2.status.success());
    let out_after_allow = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "--file", "src/orders/b.rs", "--strict"])
        .output()
        .unwrap();
    assert!(out_after_allow.status.success(), "allow ska dämpa paret");

    // 7. Test includes ownership direkt
    let frag_path = docs.join("arch_extra.json");
    let mut frag_with_pair = frag.clone();
    frag_with_pair.allow_duplicate_pairs = vec!["billing::foo <-> orders::bar".into()];
    std::fs::write(&frag_path, frag_with_pair.to_canonical_json().unwrap()).unwrap();
    mutate_arch_atomic_in_root(&dir, &docs.join("arch.json"), |spec| {
        apply_allow_duplicate_pair_toggle(spec, "billing::foo <-> orders::bar", true)
            .map_err(|e| e.to_string())
    })
    .unwrap();
    let frag_after =
        ArchIncludeSpec::from_json_str(&std::fs::read_to_string(&frag_path).unwrap()).unwrap();
    assert_eq!(
        frag_after.allow_duplicate_pairs,
        vec!["billing::foo <-> orders::bar".to_string()]
    );

    // 8. Restore återaktiverar träffen
    let out_restore = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "restore", &allow_key])
        .output()
        .unwrap();
    assert!(out_restore.status.success());
    let out_after_restore = Command::new(&bin)
        .current_dir(&dir)
        .args(["dupes", "--file", "src/orders/b.rs", "--strict"])
        .output()
        .unwrap();
    assert_eq!(out_after_restore.status.code(), Some(1));

    // 9. Determinism: samma ordning även om filerna vänds
    let rs_a = to_observed(scan_rust_source("src/billing/a.rs", fn_a).unwrap(), 15);
    let rs_b = to_observed(scan_rust_source("src/orders/b.rs", fn_b).unwrap(), 15);
    let spec = two_block_spec();
    let e1 =
        evaluate_architecture_full(&spec, &[rs_a.clone(), rs_b.clone()], &[], &[], false).unwrap();
    let e2 = evaluate_architecture_full(&spec, &[rs_b, rs_a], &[], &[], false).unwrap();
    assert_eq!(
        compute_dupes_report(&e1, &default_opts()).unwrap(),
        compute_dupes_report(&e2, &default_opts()).unwrap()
    );

    // 10. review direkt mot identisk bas ger Ok
    let rev_ok = compute_review_report("main", &e1, &e1, &[]);
    assert_eq!(rev_ok.verdict, ReviewVerdict::Ok);
    assert!(rev_ok.duplicate_warnings.is_empty());

    // 11. Skrivskyddat --root skapar inga nya filer i målmappen
    let ext = temp_dir("readonly");
    std::fs::create_dir_all(ext.join("docs")).unwrap();
    std::fs::create_dir_all(ext.join("src/billing")).unwrap();
    std::fs::write(ext.join("docs/arch.json"), spec.to_canonical_json().unwrap()).unwrap();
    std::fs::write(ext.join("src/billing/a.rs"), fn_a).unwrap();
    let out_ro = Command::new(&bin)
        .args(["dupes", "--root", ext.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out_ro.status.success());
    assert!(!ext.join(".nordarch").exists(), "--root får aldrig skapa .nordarch/");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&ext);
}

#[test]
fn csharp_ops_generic_calls_and_expression_body_edges() {
    let cs_ops = r#"
namespace Demo.Ops {
    public class Rules {
        public bool CheckAnd(int a, int b) {
            var x = Parse<Order>(a);
            if (x == 1 && b > 0) { return true; }
            if (a != b && b < 9) { return !false; }
            return false;
        }
        public bool CheckOr(int a, int b) {
            var x = Parse<Order>(a);
            if (x == 1 || b > 0) { return true; }
            if (a == b || b < 9) { return false; }
            return false;
        }
        public Foo BuildExpr(int id) => new Foo { Id = id, Name = "ok" };
        public Foo BuildExprOther(int id) => new Foo { Id = id, Name = "no" };
    }
}
"#;
    let cs_ops_res = scan_csharp_source("src/billing/Ops.cs", cs_ops).unwrap();
    let check_and = cs_ops_res.functions.iter().find(|f| f.name == "CheckAnd").unwrap();
    let check_or = cs_ops_res.functions.iter().find(|f| f.name == "CheckOr").unwrap();
    assert_ne!(check_and.exact_hash, check_or.exact_hash, "&&/!= ska skilja sig från ||/==");
    assert!(check_and.call_targets.contains(&"parse".to_string()), "generiskt anrop Parse<Order> saknades");
    assert_eq!(check_and.param_count, 2);

    // Trunkerad C#-fil direkt efter `=>` ska aldrig orsaka slice-panik
    let truncated = "namespace Demo.Ops { public class Broken { public int Bad(int x) =>";
    let _ = scan_csharp_source("src/billing/Broken.cs", truncated);
}

#[test]
fn dispatch_err_fallback_and_struct_literal_presets_ignored() {
    let tables = r#"
pub fn decal_from_name(s: &str) -> Result<DecalPattern, RecipeError> {
    match s {
        "soft_disc" => Ok(DecalPattern::SoftDisc),
        "cracks" => Ok(DecalPattern::Cracks),
        "ring" => Ok(DecalPattern::Ring),
        "streak" => Ok(DecalPattern::Streak),
        "noise_patch" => Ok(DecalPattern::NoisePatch),
        _ => Err(RecipeError::InvalidValue(format!("unknown decal '{s}'"))),
    }
}

pub fn brush_from_name(s: &str) -> Result<BrushMode, StudioError> {
    match s {
        "raise" => Ok(BrushMode::Raise),
        "lower" => Ok(BrushMode::Lower),
        "smooth" => Ok(BrushMode::Smooth),
        "flatten" => Ok(BrushMode::Flatten),
        "paint" => Ok(BrushMode::Paint),
        _ => Err(StudioError::Validation(format!("unknown brush '{s}'"))),
    }
}
"#;
    let presets = r#"
pub fn conical_default() -> FloraSpec {
    FloraSpec {
        trunk_height: 5.4,
        trunk_radius: 0.24,
        taper: 0.22,
        branch_tiers: 6,
        branches_per_tier: 6,
        branch_spread: 0.78,
        canopy_radius: 1.95,
        canopy_style: FloraStyle::Conical,
        trunk_color: [0.22, 0.14, 0.08],
        canopy_base_color: [0.04, 0.15, 0.04],
        canopy_tip_color: [0.10, 0.30, 0.07],
        canopy_softness: 0.45,
        seed: 101,
    }
}

pub fn broad_default() -> FloraSpec {
    FloraSpec {
        trunk_height: 3.1,
        trunk_radius: 0.26,
        taper: 0.40,
        branch_tiers: 3,
        branches_per_tier: 4,
        branch_spread: 0.85,
        canopy_radius: 2.05,
        canopy_style: FloraStyle::Broad,
        trunk_color: [0.26, 0.17, 0.10],
        canopy_base_color: [0.06, 0.20, 0.04],
        canopy_tip_color: [0.18, 0.38, 0.06],
        canopy_softness: 0.65,
        seed: 202,
    }
}
"#;
    let eval = evaluate_architecture_full(
        &two_block_spec(),
        &[
            to_observed(scan_rust_source("src/billing/tables.rs", tables).unwrap(), 10),
            to_observed(scan_rust_source("src/orders/presets.rs", presets).unwrap(), 10),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let report = compute_dupes_report(&eval, &default_opts()).unwrap();
    assert!(
        report.pairs.is_empty(),
        "Orelaterade match-tabeller med Err-fallback och rena struct-presets ska inte flaggas: {:?}",
        report.pairs
    );
}
