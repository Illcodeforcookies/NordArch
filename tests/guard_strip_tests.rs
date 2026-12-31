use nordarch::analyzer::{detect_guard_language, sanitize_source};

fn assert_newlines_preserved(lang: Option<&str>, src: &str, strip_comments: bool, strip_strings: bool) -> String {
    let out = sanitize_source(lang, src, strip_comments, strip_strings);
    assert_eq!(
        src.matches('\n').count(),
        out.matches('\n').count(),
        "Antal radbrytningar ändrades för språk {lang:?}"
    );
    assert_eq!(
        src.len(),
        out.len(),
        "Bytelängd ändrades för språk {lang:?}"
    );
    out
}

#[test]
fn detects_supported_guard_languages() {
    assert_eq!(detect_guard_language("src/Core/Foo.cs"), Some("csharp"));
    assert_eq!(detect_guard_language("src/lib.rs"), Some("rust"));
    assert_eq!(detect_guard_language("app/parser.py"), Some("python"));
    assert_eq!(detect_guard_language("ui/mod.ts"), Some("typescript"));
    assert_eq!(detect_guard_language("ui/mod.tsx"), Some("typescript"));
    assert_eq!(detect_guard_language("ui/app.js"), Some("javascript"));
    assert_eq!(detect_guard_language("sql/init.sql"), Some("sql"));
    assert_eq!(detect_guard_language("views/Main.axaml"), Some("axaml"));
}

#[test]
fn strips_csharp_comments_verbatim_interpolated_and_raw_strings() {
    let src = r#"// TryParseSwedishDouble(x)
/* flerradig
   TryParseSwedishDouble(y) */
var a = "TryParseSwedishDouble(str)";
var b = @"rad1
TryParseSwedishDouble(verb) ""ok""";
var c = $"prefix {TryParseSwedishDouble(expr)} suffix {{TryParseSwedishDouble(esc)}}";
var d = $"""
TryParseSwedishDouble(raw_txt)
{TryParseSwedishDouble(raw_expr)}
""";
var ok = TryParseSwedishDouble(real);
"#;
    let only_comments = assert_newlines_preserved(Some("csharp"), src, true, false);
    assert!(!only_comments.contains("TryParseSwedishDouble(x)"));
    assert!(!only_comments.contains("TryParseSwedishDouble(y)"));
    assert!(only_comments.contains("TryParseSwedishDouble(str)"));
    assert!(only_comments.contains("TryParseSwedishDouble(real)"));

    let both = assert_newlines_preserved(Some("csharp"), src, true, true);
    assert!(!both.contains("TryParseSwedishDouble(x)"));
    assert!(!both.contains("TryParseSwedishDouble(y)"));
    assert!(!both.contains("TryParseSwedishDouble(str)"));
    assert!(!both.contains("TryParseSwedishDouble(verb)"));
    assert!(both.contains("TryParseSwedishDouble(expr)"));
    assert!(!both.contains("TryParseSwedishDouble(esc)"));
    assert!(!both.contains("TryParseSwedishDouble(raw_txt)"));
    assert!(both.contains("TryParseSwedishDouble(raw_expr)"));
    assert!(both.contains("TryParseSwedishDouble(real)"));
}

#[test]
fn strips_rust_nested_comments_raw_strings_and_preserves_lifetimes() {
    let src = r##"// custom_parse(line)
/* yttre /* nästlad custom_parse(nested) */ fortfarande kommentar custom_parse(outer) */
pub fn borrow<'a, 'static>(s: &'a str) -> &'a str {
    let _c = 'x';
    let _esc = '\n';
    let _hex = '\x41';
    let _uni = '\u{00e4}';
    let _b = b'z';
    let _s = "custom_parse(lit)";
    let _r = r#"custom_parse(raw) "hej" "#;
    let _br = br#"custom_parse(braw)"#;
    custom_parse(s)
}
"##;
    let both = assert_newlines_preserved(Some("rust"), src, true, true);
    assert!(!both.contains("custom_parse(line)"));
    assert!(!both.contains("custom_parse(nested)"));
    assert!(!both.contains("custom_parse(outer)"));
    assert!(!both.contains("custom_parse(lit)"));
    assert!(!both.contains("custom_parse(raw)"));
    assert!(!both.contains("custom_parse(braw)"));
    assert!(both.contains("pub fn borrow<'a, 'static>(s: &'a str) -> &'a str"));
    assert!(both.contains("custom_parse(s)"));
}

#[test]
fn strips_python_comments_triple_and_fstrings() {
    let src = r#"# parse_amount(comment)
DOC = """
parse_amount(doc)
"""
RAW = r'parse_amount(raw)'
MSG = f"hej {parse_amount(fexpr)} och {{parse_amount(fesc)}}"
VAL = parse_amount(real)
"#;
    let both = assert_newlines_preserved(Some("python"), src, true, true);
    assert!(!both.contains("parse_amount(comment)"));
    assert!(!both.contains("parse_amount(doc)"));
    assert!(!both.contains("parse_amount(raw)"));
    assert!(both.contains("parse_amount(fexpr)"));
    assert!(!both.contains("parse_amount(fesc)"));
    assert!(both.contains("parse_amount(real)"));
}

#[test]
fn strips_ts_comments_and_template_literals_with_nested_braces() {
    let src = r#"// makePdf(comment)
/* makePdf(block) */
const a = "makePdf(str)";
const b = `prefix ${obj({ k: makePdf(tpl) })} mid makePdf(tpl_txt)`;
const c = makePdf(real);
"#;
    let both = assert_newlines_preserved(Some("typescript"), src, true, true);
    assert!(!both.contains("makePdf(comment)"));
    assert!(!both.contains("makePdf(block)"));
    assert!(!both.contains("makePdf(str)"));
    assert!(both.contains("makePdf(tpl)"));
    assert!(!both.contains("makePdf(tpl_txt)"));
    assert!(both.contains("makePdf(real)"));
}

#[test]
fn strips_sql_comments_single_quoted_and_dollar_quoted_strings() {
    let src = r#"-- exec_raw(comment)
/* exec_raw(block) */
SELECT 'exec_raw(str) ''ok''', $$exec_raw(dollar)$$, $tag$exec_raw(tag)$tag$, exec_raw(real);
"#;
    let both = assert_newlines_preserved(Some("sql"), src, true, true);
    assert!(!both.contains("exec_raw(comment)"));
    assert!(!both.contains("exec_raw(block)"));
    assert!(!both.contains("exec_raw(str)"));
    assert!(!both.contains("exec_raw(dollar)"));
    assert!(!both.contains("exec_raw(tag)"));
    assert!(both.contains("exec_raw(real)"));
}

#[test]
fn strips_utf8_swedish_comments_preserving_byte_length() {
    let src = "// åäö svensk kommentar bad_call()\nlet x = bad_call(1); // åäö\n";
    let both = assert_newlines_preserved(Some("rust"), src, true, true);
    assert!(!both.contains("bad_call()"));
    assert!(both.contains("let x = bad_call(1);"));
}
