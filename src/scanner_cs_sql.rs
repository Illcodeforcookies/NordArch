use super::scanner_cs_lexer::{CsTokKind, CsToken};
use crate::scanner_sql::analyze_embedded_sql;
use crate::schema::LineIndex;
use std::collections::BTreeSet;

pub(super) struct CsSqlSignals {
    pub(super) imports: BTreeSet<String>,
    pub(super) refs: BTreeSet<String>,
}

pub(super) fn scan_cs_sql_signals(
    clean: &str,
    tokens: &[CsToken],
    existing_imports: &BTreeSet<String>,
) -> CsSqlSignals {
    let mut signals = CsSqlSignals {
        imports: BTreeSet::new(),
        refs: BTreeSet::new(),
    };

    for imp in existing_imports {
        if let Some(driver) = detect_db_driver(imp) {
            signals.imports.insert(format!("sql_db_use::{driver}"));
        }
    }

    let index = LineIndex::from_source(clean);
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.kind != CsTokKind::StringLit {
            i += 1;
            continue;
        }
        let Some(raw) = clean.get(tok.start..tok.end) else {
            i += 1;
            continue;
        };

        if raw.starts_with('$') || raw.starts_with("@$") {
            let line = index.line_of_byte(tok.start);
            let active_interp = has_active_interpolation(tokens, i);
            let text = extract_cs_string_text(raw, true);
            let mut info = analyze_embedded_sql(&text);
            if !info.is_sql && is_concat_neighbor(tokens, i, i) {
                info = analyze_embedded_sql(&format!("{text} __interp__"));
            }
            if info.is_sql {
                record_embedded_sql_info(&mut signals, info);
                if active_interp || is_concat_neighbor(tokens, i, i) {
                    let kind = if active_interp { "interp" } else { "concat" };
                    signals.imports.insert(format!("sql_unsafe::{line}:{kind}"));
                } else if is_format_call(tokens, i) && has_format_placeholder(&text) {
                    signals.imports.insert(format!("sql_unsafe::{line}:format"));
                }
            }
            i += 1;
            continue;
        }

        // Sammanfoga direkt konkatenerade konstanta strängliteraler ("SELECT ... " + "FROM ...")
        let chain_start = i;
        let mut merged = extract_cs_string_text(raw, false);
        let mut j = i;
        while j + 2 < tokens.len() && is_plus_tok(&tokens[j + 1]) && tokens[j + 2].kind == CsTokKind::StringLit {
            let next_raw = clean.get(tokens[j + 2].start..tokens[j + 2].end).unwrap_or("");
            if next_raw.starts_with('$') || next_raw.starts_with("@$") {
                break;
            }
            merged.push_str(&extract_cs_string_text(next_raw, false));
            j += 2;
        }

        let dyn_concat = is_concat_neighbor(tokens, chain_start, j);
        let mut info = analyze_embedded_sql(&merged);
        if !info.is_sql && dyn_concat {
            info = analyze_embedded_sql(&format!("{merged} __interp__"));
        }
        if info.is_sql {
            let line = index.line_of_byte(tokens[chain_start].start);
            record_embedded_sql_info(&mut signals, info);
            if dyn_concat {
                signals.imports.insert(format!("sql_unsafe::{line}:concat"));
            } else if is_format_call(tokens, chain_start) && has_format_placeholder(&merged) {
                signals.imports.insert(format!("sql_unsafe::{line}:format"));
            }
        }
        i = j + 1;
    }

    signals
}

fn record_embedded_sql_info(
    signals: &mut CsSqlSignals,
    info: crate::scanner_sql::EmbeddedSqlInfo,
) {
    signals
        .imports
        .insert("sql_db_use::embedded_sql".to_string());
    for tbl in info.table_refs {
        signals.imports.insert(format!("sql_ref::{tbl}"));
        signals.refs.insert(tbl);
    }
    for tbl in info.read_tables {
        signals.imports.insert(format!("sql_read::{tbl}"));
    }
    for tbl in info.write_tables {
        signals.imports.insert(format!("sql_write::{tbl}"));
    }
}

fn detect_db_driver(imp: &str) -> Option<&'static str> {
    let payload = imp
        .strip_prefix("using::")
        .or_else(|| imp.strip_prefix("global_using::"))
        .or_else(|| imp.strip_prefix("csproj_using::"))
        .or_else(|| imp.strip_prefix("type::"))?;
    if payload == "Microsoft.Data.Sqlite" || payload.starts_with("Microsoft.Data.Sqlite.") || matches!(payload, "SqliteConnection" | "SqliteCommand") {
        return Some("Microsoft.Data.Sqlite");
    }
    if payload == "Npgsql" || payload.starts_with("Npgsql.") || matches!(payload, "NpgsqlConnection" | "NpgsqlCommand") {
        return Some("Npgsql");
    }
    if payload == "Dapper" || payload.starts_with("Dapper.") {
        return Some("Dapper");
    }
    if payload == "System.Data.SQLite" || payload.starts_with("System.Data.SQLite.") || payload == "SQLite" || payload.starts_with("SQLite.") {
        return Some("System.Data.SQLite");
    }
    if payload == "Microsoft.EntityFrameworkCore" || payload.starts_with("Microsoft.EntityFrameworkCore.") {
        return Some("EntityFrameworkCore");
    }
    if payload == "Microsoft.Data.SqlClient" || payload == "System.Data.SqlClient" {
        return Some("SqlClient");
    }
    None
}

fn has_active_interpolation(tokens: &[CsToken], lit_idx: usize) -> bool {
    let lit = &tokens[lit_idx];
    tokens[..lit_idx]
        .iter()
        .rev()
        .take_while(|t| t.start >= lit.start)
        .any(|t| t.end <= lit.end)
}

fn is_plus_tok(tok: &CsToken) -> bool {
    matches!(tok.kind, CsTokKind::OtherPunct('+'))
}

fn is_concat_neighbor(tokens: &[CsToken], start_idx: usize, end_idx: usize) -> bool {
    let prev_plus = start_idx > 0 && is_plus_tok(&tokens[start_idx - 1]);
    let next_plus = end_idx + 1 < tokens.len() && is_plus_tok(&tokens[end_idx + 1]);
    prev_plus || next_plus
}

fn is_format_call(tokens: &[CsToken], start_idx: usize) -> bool {
    if start_idx < 2 || tokens[start_idx - 1].kind != CsTokKind::LParen {
        return false;
    }
    matches!(&tokens[start_idx - 2].kind, CsTokKind::Ident { text, .. } if text == "Format")
}

fn has_format_placeholder(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        if bytes[i] == b'{' {
            if bytes[i + 1] == b'{' {
                i += 2;
                continue;
            }
            if bytes[i + 1].is_ascii_digit() {
                let mut k = i + 2;
                while k < bytes.len() && bytes[k].is_ascii_digit() {
                    k += 1;
                }
                if k < bytes.len() && matches!(bytes[k], b'}' | b',' | b':') {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn extract_cs_string_text(raw: &str, interpolated: bool) -> String {
    let rest = raw.trim_start_matches(['$', '@']);
    let body = if rest.starts_with("\"\"\"") {
        let q = rest.bytes().take_while(|&b| b == b'"').count();
        &rest[q..rest.len().saturating_sub(q)]
    } else if rest.starts_with('"') && rest.ends_with('"') && rest.len() >= 2 {
        &rest[1..rest.len() - 1]
    } else {
        rest
    };
    let verbatim = raw.contains('@') || rest.starts_with("\"\"\"");
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if verbatim && c == '"' && chars.peek() == Some(&'"') {
            chars.next();
            out.push('"');
        } else if !verbatim && c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            }
        } else if interpolated && c == '{' {
            if chars.peek() == Some(&'{') && !raw.starts_with("$$") {
                chars.next();
                out.push('{');
                continue;
            }
            let mut depth = 1usize;
            for inner in chars.by_ref() {
                if inner == '{' {
                    depth += 1;
                } else if inner == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            out.push_str(" __interp__ ");
        } else {
            out.push(c);
        }
    }
    out
}
