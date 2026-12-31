use nordarch::analyzer::{
    compute_dupes_report, evaluate_architecture_full, DupeMatchKind, DupesOptions,
    DEFAULT_DUPE_STRICT_THRESHOLD_PCT, DEFAULT_DUPE_THRESHOLD_PCT,
};
use nordarch::scanner_cs::scan_csharp_source;
use nordarch::scanner_py::scan_python_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::scanner_ts::scan_ts_source;
use nordarch::schema::{
    ArchSpec, BlockSpec, BlockStatus, MetaSpec, ObservedFile, RulesSpec, ScanResult,
    UnmappedFileMode, ZoneSpec,
};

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

fn two_block_spec(langs: &[&str]) -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        includes: vec![],
        meta: MetaSpec {
            project: "DupesDemo".into(),
            languages: langs.iter().map(|s| (*s).to_string()).collect(),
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

#[test]
fn exact_renamed_clones_detected_in_all_four_languages() {
    // 1. Rust
    let rs_a = r#"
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
    let rs_b = r#"
pub fn compute_total(rows: &[i64], fee: i64) -> i64 {
    let mut acc = 10;
    for entry in rows {
        if *entry > 5 {
            acc += (*entry) * 7 + 9;
        } else {
            acc -= 11;
        }
    }
    if acc > 999 {
        return acc + fee;
    }
    acc
}
"#;
    let rs_eval = evaluate_architecture_full(
        &two_block_spec(&["rust"]),
        &[
            to_observed(scan_rust_source("src/billing/a.rs", rs_a).unwrap(), 15),
            to_observed(scan_rust_source("src/orders/b.rs", rs_b).unwrap(), 15),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let rs_rep = compute_dupes_report(&rs_eval, &default_opts()).unwrap();
    assert_eq!(rs_rep.pairs.len(), 1, "Rust exact clone missing: {rs_rep:?}");
    assert_eq!(rs_rep.pairs[0].match_kind, DupeMatchKind::Exact);
    assert_eq!(rs_rep.pairs[0].similarity_pct, 100);
    assert!(rs_rep.pairs[0].cross_block);

    // 2. Python
    let py_a = r#"
def parse_money(raw: str, rate: int) -> int:
    total = 0
    cleaned = raw.strip()
    for part in cleaned.split(","):
        if len(part) > 0:
            total = total + int(part) * rate
        else:
            total = total - 1
    if total < 0:
        return 0
    return total
"#;
    let py_b = r#"
def parse_amount(text: str, mult: int) -> int:
    acc = 5
    norm = text.strip()
    for chunk in norm.split(";"):
        if len(chunk) > 2:
            acc = acc + int(chunk) * mult
        else:
            acc = acc - 9
    if acc < 10:
        return 1
    return acc
"#;
    let py_eval = evaluate_architecture_full(
        &two_block_spec(&["python"]),
        &[
            to_observed(scan_python_source("src/billing/a.py", py_a).unwrap(), 14),
            to_observed(scan_python_source("src/orders/b.py", py_b).unwrap(), 14),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let py_rep = compute_dupes_report(&py_eval, &default_opts()).unwrap();
    assert_eq!(py_rep.pairs.len(), 1, "Python exact clone missing: {py_rep:?}");
    assert_eq!(py_rep.pairs[0].match_kind, DupeMatchKind::Exact);
    assert_eq!(py_rep.pairs[0].similarity_pct, 100);

    // 3. C#
    let cs_a = r#"
namespace Demo.Billing {
    public class Calculator {
        public int SumPrice(int[] values, int tax) {
            int total = 0;
            foreach (var v in values) {
                if (v > 0) {
                    total = total + v * 2;
                } else {
                    total = total - 3;
                }
            }
            if (total > 50) {
                return total + tax;
            }
            return total;
        }
    }
}
"#;
    let cs_b = r#"
namespace Demo.Orders {
    public class Pricer {
        public int AddAmounts(int[] nums, int fee) {
            int acc = 1;
            foreach (var n in nums) {
                if (n > 10) {
                    acc = acc + n * 4;
                } else {
                    acc = acc - 8;
                }
            }
            if (acc > 90) {
                return acc + fee;
            }
            return acc;
        }
    }
}
"#;
    let cs_eval = evaluate_architecture_full(
        &two_block_spec(&["csharp"]),
        &[
            to_observed(scan_csharp_source("src/billing/Calc.cs", cs_a).unwrap(), 18),
            to_observed(scan_csharp_source("src/orders/Pricer.cs", cs_b).unwrap(), 18),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let cs_rep = compute_dupes_report(&cs_eval, &default_opts()).unwrap();
    assert_eq!(cs_rep.pairs.len(), 1, "C# exact clone missing: {cs_rep:?}");
    assert_eq!(cs_rep.pairs[0].match_kind, DupeMatchKind::Exact);
    assert_eq!(cs_rep.pairs[0].similarity_pct, 100);

    // 4. TS/JS (inkl. arrow function + cross TS <-> JS)
    let ts_a = r#"
export function scoreOrder(items: number[], bonus: number): number {
    let total = 0;
    for (const item of items) {
        if (item > 0) {
            total = total + item * 2;
        } else {
            total = total - 1;
        }
    }
    if (total > 100) {
        return total + bonus;
    }
    return total;
}
"#;
    let js_b = r#"
export const calcRank = (rows, extra) => {
    let acc = 5;
    for (const row of rows) {
        if (row > 9) {
            acc = acc + row * 3;
        } else {
            acc = acc - 4;
        }
    }
    if (acc > 200) {
        return acc + extra;
    }
    return acc;
};
"#;
    let ts_eval = evaluate_architecture_full(
        &two_block_spec(&["typescript", "javascript"]),
        &[
            to_observed(scan_ts_source("src/billing/score.ts", ts_a).unwrap(), 16),
            to_observed(scan_ts_source("src/orders/rank.js", js_b).unwrap(), 16),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let ts_rep = compute_dupes_report(&ts_eval, &default_opts()).unwrap();
    assert_eq!(ts_rep.pairs.len(), 1, "TS/JS exact clone missing: {ts_rep:?}");
    assert_eq!(ts_rep.pairs[0].match_kind, DupeMatchKind::Exact);
    assert_eq!(ts_rep.pairs[0].similarity_pct, 100);
}

#[test]
fn structural_and_hybrid_matches_detected() {
    let struct_a = r#"
pub fn compute_discount(prices: &[i64], rate: i64) -> i64 {
    let mut total = 0;
    for p in prices {
        if *p > 10 {
            total += *p * rate;
        } else {
            total += 1;
        }
    }
    let adjusted = total - 5;
    if adjusted > 100 {
        return adjusted - 20;
    }
    if adjusted < 0 {
        return 0;
    }
    adjusted
}
"#;
    let struct_b = r#"
pub fn compute_markup(costs: &[i64], factor: i64) -> i64 {
    let mut sum = 0;
    for c in costs {
        if *c > 25 {
            sum += *c * factor;
        } else {
            sum += 2;
        }
    }
    let updated = sum - 9;
    if updated > 500 {
        return updated - 40;
    }
    if updated < 0 {
        return 0;
    }
    let final_val = updated;
    final_val
}
"#;
    let eval_s = evaluate_architecture_full(
        &two_block_spec(&["rust"]),
        &[
            to_observed(scan_rust_source("src/billing/disc.rs", struct_a).unwrap(), 20),
            to_observed(scan_rust_source("src/orders/mark.rs", struct_b).unwrap(), 22),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let rep_s = compute_dupes_report(&eval_s, &default_opts()).unwrap();
    assert!(!rep_s.pairs.is_empty(), "Expected structural match");
    assert_eq!(rep_s.pairs[0].match_kind, DupeMatchKind::Structural);
    assert!(rep_s.pairs[0].similarity_pct >= 85);

    // Hybrid: parse_money vs parse_amount (olika kontrollflöde men samma domänanrop + shape + "parse")
    let hyb_a = r#"
pub fn parse_money(raw: &str) -> i64 {
    let trimmed = strip_currency_symbol(raw);
    let normalized = replace_decimal_sep(trimmed);
    let cents = convert_to_minor_units(normalized);
    if cents < 0 {
        return 0;
    }
    validate_amount_bounds(cents);
    cents
}
"#;
    let hyb_b = r#"
pub fn parse_amount(input: &str) -> i64 {
    let a = strip_currency_symbol(input);
    let b = replace_decimal_sep(a);
    let out = convert_to_minor_units(b);
    let ok = validate_amount_bounds(out);
    match ok {
        true => out,
        false => {
            if out > 10 {
                return out;
            }
            0
        }
    }
}
"#;
    let eval_h = evaluate_architecture_full(
        &two_block_spec(&["rust"]),
        &[
            to_observed(scan_rust_source("src/billing/money.rs", hyb_a).unwrap(), 14),
            to_observed(scan_rust_source("src/orders/amount.rs", hyb_b).unwrap(), 18),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let rep_h = compute_dupes_report(&eval_h, &default_opts()).unwrap();
    assert!(!rep_h.pairs.is_empty(), "Expected hybrid parse_money/parse_amount match: {rep_h:?}");
    assert_eq!(rep_h.pairs[0].match_kind, DupeMatchKind::Hybrid);
    assert!(rep_h.pairs[0].similarity_pct >= 85);
}

#[test]
fn false_positive_guards_ignore_short_tests_generic_and_dispatch_tables() {
    let rs_guards = r#"
pub fn tiny_a(x: i32) -> i32 {
    x + 1
}

pub fn tiny_b(y: i32) -> i32 {
    y + 1
}

pub fn generic_a(items: &[i32]) -> Vec<i32> {
    let mut out = Vec::new();
    for item in items.iter() {
        out.push(item.clone());
    }
    out.into_iter().collect()
}

pub fn generic_b(rows: &[i32]) -> Vec<i32> {
    let mut res = Vec::new();
    for r in rows.iter() {
        res.push(r.clone());
    }
    res.into_iter().collect()
}

pub fn label_color(c: Color) -> &'static str {
    match c {
        Color::Red => "red",
        Color::Blue => "blue",
        Color::Green => "green",
        Color::Yellow => "yellow",
        Color::Black => "black",
        Color::White => "white",
    }
}

pub fn label_status(s: Status) -> &'static str {
    match s {
        Status::Open => "open",
        Status::Closed => "closed",
        Status::Pending => "pending",
        Status::Done => "done",
        Status::Idle => "idle",
        Status::Error => "error",
    }
}

#[cfg(test)]
mod tests {
    pub fn test_clone_one(items: &[i64], tax: i64) -> i64 {
        let mut sum = 0;
        for value in items {
            if *value > 0 { sum += (*value) * 2 + 1; } else { sum -= 3; }
        }
        if sum > 100 { return sum + tax; }
        sum
    }
    pub fn test_clone_two(rows: &[i64], fee: i64) -> i64 {
        let mut acc = 1;
        for entry in rows {
            if *entry > 0 { acc += (*entry) * 2 + 1; } else { acc -= 3; }
        }
        if acc > 100 { return acc + fee; }
        acc
    }
}
"#;
    let eval_rs = evaluate_architecture_full(
        &two_block_spec(&["rust"]),
        &[to_observed(scan_rust_source("src/billing/guards.rs", rs_guards).unwrap(), 70)],
        &[],
        &[],
        false,
    )
    .unwrap();
    let rep_rs = compute_dupes_report(&eval_rs, &default_opts()).unwrap();
    // generic_a/generic_b har identiska tokens utan domänanrop så den ska ev. bara filtreras om kort;
    // kontrollera att korta funktioner, #[cfg(test)] och dispatch-tabeller aldrig triggar!
    for p in &rep_rs.pairs {
        for name in [&p.source.name, &p.existing.name] {
            assert!(!name.contains("tiny_"), "tiny fn falsklarm: {p:?}");
            assert!(!name.contains("test_clone"), "test fn falsklarm: {p:?}");
            assert!(!name.contains("label_"), "dispatch table falsklarm: {p:?}");
        }
    }

    let cs_tests = r#"
namespace Demo.Tests {
    public class SampleTests {
        [Fact]
        public int TestOne(int[] values, int tax) {
            int total = 0;
            foreach (var v in values) {
                if (v > 0) { total = total + v * 2; } else { total = total - 3; }
            }
            if (total > 50) { return total + tax; }
            return total;
        }
        [Test]
        public int TestTwo(int[] nums, int fee) {
            int acc = 1;
            foreach (var n in nums) {
                if (n > 0) { acc = acc + n * 2; } else { acc = acc - 3; }
            }
            if (acc > 50) { return acc + fee; }
            return acc;
        }
    }
}
"#;
    let eval_cs = evaluate_architecture_full(
        &two_block_spec(&["csharp"]),
        &[to_observed(scan_csharp_source("src/billing/T.cs", cs_tests).unwrap(), 24)],
        &[],
        &[],
        false,
    )
    .unwrap();
    assert!(compute_dupes_report(&eval_cs, &default_opts()).unwrap().pairs.is_empty());

    // Orelaterade funktioner med bara generiska stdlib-anrop & olika struktur -> 0 träffar
    let stdlib_only = r#"
pub fn collect_labels(items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in items.iter() {
        out.push(item.clone());
    }
    out.into_iter().collect()
}

pub fn pick_first_match(rows: &[String], needle: &str) -> Option<String> {
    let count = rows.len();
    if count == 0 {
        return None;
    }
    let found = rows.iter().find(|r| r.contains(needle));
    match found {
        Some(v) => Some(v.to_string()),
        None => Some(needle.to_owned()),
    }
}
"#;
    let eval_gen = evaluate_architecture_full(
        &two_block_spec(&["rust"]),
        &[to_observed(scan_rust_source("src/billing/gen.rs", stdlib_only).unwrap(), 24)],
        &[],
        &[],
        false,
    )
    .unwrap();
    assert!(compute_dupes_report(&eval_gen, &default_opts()).unwrap().pairs.is_empty());
}
