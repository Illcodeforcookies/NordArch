use crate::schema::{
    extract_preceding_comment, normalize_rel_path, normalize_signature, strip_utf8_bom,
    CommentStyle, ContractItem, ContractKind, ContractMember, LineIndex, ModuleDecl, ScanError,
    ScanResult,
};
use std::collections::BTreeSet;

#[path = "scanner_sql_lexer.rs"]
mod scanner_sql_lexer;
use scanner_sql_lexer::{
    find_kw_byte, find_kw_pos, find_lparen_end, find_matching_rparen, ident_name, is_any_kw,
    is_kw, is_sql_non_table_kw, lex_sql, read_qualified_ident, skip_if_exists,
    skip_if_not_exists, skip_only, split_top_commas, unquoted_kw, SqlTokKind, SqlToken,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbeddedSqlInfo {
    pub is_sql: bool,
    pub table_refs: Vec<String>,
    pub read_tables: Vec<String>,
    pub write_tables: Vec<String>,
}

pub fn scan_sql_source(rel_path: &str, source: &str) -> Result<ScanResult, ScanError> {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(source);
    let tokens = lex_sql(&norm_path, clean, false)?;
    let index = LineIndex::from_source(clean);

    let mut symbols = BTreeSet::new();
    let mut modules = BTreeSet::new();
    let mut contracts = Vec::new();
    let mut table_refs = BTreeSet::new();
    let mut read_tables = BTreeSet::new();
    let mut write_tables = BTreeSet::new();
    let mut defined_names = BTreeSet::new();

    for stmt in split_statements(&tokens) {
        if stmt.is_empty() {
            continue;
        }
        parse_statement(
            stmt,
            clean,
            &index,
            &mut symbols,
            &mut modules,
            &mut contracts,
            &mut table_refs,
            &mut read_tables,
            &mut write_tables,
            &mut defined_names,
        );
    }

    let refs: Vec<String> = table_refs.iter().cloned().collect();
    let mut import_set: BTreeSet<String> = table_refs
        .into_iter()
        .filter(|t| !defined_names.contains(t))
        .map(|t| format!("sql_ref::{t}"))
        .collect();
    for t in read_tables {
        if !defined_names.contains(&t) {
            import_set.insert(format!("sql_read::{t}"));
        }
    }
    for t in write_tables {
        if !defined_names.contains(&t) {
            import_set.insert(format!("sql_write::{t}"));
        }
    }
    let imports: Vec<String> = import_set.into_iter().collect();

    Ok(ScanResult {
        path: norm_path,
        language: "sql".to_string(),
        imports,
        reexports: Vec::new(),
        modules: modules.into_iter().collect(),
        symbols: symbols.into_iter().collect(),
        contracts,
        functions: Vec::new(),
        refs,
        state_signals: Vec::new(),
        ignored_test_items: 0,
    })
}

pub fn analyze_embedded_sql(raw_sql: &str) -> EmbeddedSqlInfo {
    let Ok(tokens) = lex_sql("<embedded>", raw_sql, true) else {
        return EmbeddedSqlInfo::default();
    };
    if !looks_like_sql_statement(&tokens) {
        return EmbeddedSqlInfo::default();
    }
    let mut refs = BTreeSet::new();
    let mut read_tables = BTreeSet::new();
    let mut write_tables = BTreeSet::new();
    for stmt in split_statements(&tokens) {
        let mut ctes = BTreeSet::new();
        scan_query_table_refs(stmt, &mut ctes, &mut refs, &mut read_tables, &mut write_tables);
    }
    EmbeddedSqlInfo {
        is_sql: true,
        table_refs: refs.into_iter().collect(),
        read_tables: read_tables.into_iter().collect(),
        write_tables: write_tables.into_iter().collect(),
    }
}

fn split_statements(tokens: &[SqlToken]) -> Vec<&[SqlToken]> {
    let mut stmts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate() {
        match tok.kind {
            SqlTokKind::LParen => depth += 1,
            SqlTokKind::RParen => depth = depth.saturating_sub(1),
            SqlTokKind::Semi if depth == 0 => {
                if start < idx {
                    stmts.push(&tokens[start..idx]);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        stmts.push(&tokens[start..]);
    }
    stmts
}

#[allow(clippy::too_many_arguments)]
fn parse_statement(
    stmt: &[SqlToken],
    clean: &str,
    index: &LineIndex<'_>,
    symbols: &mut BTreeSet<String>,
    modules: &mut BTreeSet<ModuleDecl>,
    contracts: &mut Vec<ContractItem>,
    table_refs: &mut BTreeSet<String>,
    read_tables: &mut BTreeSet<String>,
    write_tables: &mut BTreeSet<String>,
    defined_names: &mut BTreeSet<String>,
) {
    if is_kw(stmt, 0, "CREATE")
        && parse_create_statement(
            stmt,
            clean,
            index,
            symbols,
            modules,
            contracts,
            table_refs,
            read_tables,
            write_tables,
            defined_names,
        )
    {
        return;
    }
    let mut ctes = BTreeSet::new();
    scan_query_table_refs(stmt, &mut ctes, table_refs, read_tables, write_tables);
}

#[allow(clippy::too_many_arguments)]
fn parse_create_statement(
    stmt: &[SqlToken],
    clean: &str,
    index: &LineIndex<'_>,
    symbols: &mut BTreeSet<String>,
    modules: &mut BTreeSet<ModuleDecl>,
    contracts: &mut Vec<ContractItem>,
    table_refs: &mut BTreeSet<String>,
    read_tables: &mut BTreeSet<String>,
    write_tables: &mut BTreeSet<String>,
    defined_names: &mut BTreeSet<String>,
) -> bool {
    let decl_line = index.line_of_byte(stmt[0].start);
    let mut pos = 1usize;
    while pos < stmt.len() {
        if is_any_kw(stmt, pos, &["OR", "REPLACE", "TEMP", "TEMPORARY", "UNLOGGED", "UNIQUE", "CONCURRENTLY", "MATERIALIZED", "VIRTUAL"]) {
            pos += 1;
        } else {
            break;
        }
    }
    let kind_kw = match unquoted_kw(stmt.get(pos)) {
        Some(k @ ("TABLE" | "VIEW" | "TRIGGER" | "INDEX" | "FUNCTION")) => k,
        _ => return false,
    };
    pos += 1;
    pos = skip_if_not_exists(stmt, pos);
    let Some((bare_lower, raw_name, after_name)) = read_qualified_ident(stmt, pos) else {
        return false;
    };
    let doc = extract_preceding_comment(index, decl_line, CommentStyle::SqlDash);

    match kind_kw {
        "TABLE" => {
            symbols.insert(raw_name.clone());
            defined_names.insert(bare_lower.clone());
            modules.insert(ModuleDecl {
                name: bare_lower,
                is_pub: true,
                path_attr: Some("sql_table".to_string()),
            });
            let (members, sig_end) = parse_table_body(stmt, after_name, clean, index, table_refs);
            let sig = normalize_signature(&clean[stmt[0].start..sig_end], 110);
            contracts.push(ContractItem {
                name: raw_name,
                kind: ContractKind::Table,
                line: decl_line,
                signature: sig,
                doc,
                members,
            });
        }
        "VIEW" => {
            symbols.insert(raw_name.clone());
            defined_names.insert(bare_lower.clone());
            modules.insert(ModuleDecl {
                name: bare_lower,
                is_pub: true,
                path_attr: Some("sql_view".to_string()),
            });
            let sig_end = find_kw_byte(stmt, after_name, "AS").unwrap_or_else(|| stmt[stmt.len() - 1].end);
            let sig = normalize_signature(&clean[stmt[0].start..sig_end], 110);
            contracts.push(ContractItem {
                name: raw_name,
                kind: ContractKind::View,
                line: decl_line,
                signature: sig,
                doc,
                members: Vec::new(),
            });
            let mut ctes = BTreeSet::new();
            scan_query_table_refs(&stmt[after_name..], &mut ctes, table_refs, read_tables, write_tables);
        }
        "INDEX" | "TRIGGER" => {
            symbols.insert(raw_name.clone());
            let kind = if kind_kw == "INDEX" { ContractKind::Index } else { ContractKind::Trigger };
            let mut ctes = BTreeSet::new();
            scan_query_table_refs(&stmt[after_name..], &mut ctes, table_refs, read_tables, write_tables);
            let on_pos = find_kw_pos(stmt, after_name, "ON").unwrap_or(stmt.len());
            let sig_end = stmt.get(on_pos + 1).map(|t| t.end).unwrap_or_else(|| stmt[stmt.len() - 1].end);
            let sig = normalize_signature(&clean[stmt[0].start..sig_end], 110);
            contracts.push(ContractItem { name: raw_name, kind, line: decl_line, signature: sig, doc, members: Vec::new() });
        }
        "FUNCTION" => {
            symbols.insert(raw_name.clone());
            let close_p = find_lparen_end(stmt, after_name).unwrap_or(after_name);
            let sig_end = stmt.get(close_p).map(|t| t.end).unwrap_or_else(|| stmt[stmt.len() - 1].end);
            let sig = normalize_signature(&clean[stmt[0].start..sig_end], 110);
            contracts.push(ContractItem {
                name: raw_name,
                kind: ContractKind::Function,
                line: decl_line,
                signature: sig,
                doc,
                members: Vec::new(),
            });
        }
        _ => {}
    }
    true
}

fn parse_table_body(
    stmt: &[SqlToken],
    pos: usize,
    clean: &str,
    index: &LineIndex<'_>,
    table_refs: &mut BTreeSet<String>,
) -> (Vec<ContractMember>, usize) {
    let Some(lparen) = stmt.get(pos).filter(|t| t.kind == SqlTokKind::LParen) else {
        let end = stmt.get(pos.saturating_sub(1)).map(|t| t.end).unwrap_or(clean.len());
        return (Vec::new(), end);
    };
    let Some(rparen_idx) = find_matching_rparen(stmt, pos) else {
        return (Vec::new(), lparen.end);
    };
    let sig_end = stmt[pos - 1].end;
    let body = &stmt[pos + 1..rparen_idx];
    let mut members = Vec::new();
    for item in split_top_commas(body) {
        if item.is_empty() {
            continue;
        }
        scan_references_in_slice(item, table_refs);
        if is_any_kw(item, 0, &["PRIMARY", "FOREIGN", "UNIQUE", "CHECK", "CONSTRAINT"]) {
            continue;
        }
        if let Some(col_name) = ident_name(&item[0]) {
            let line = index.line_of_byte(item[0].start);
            let doc = extract_preceding_comment(index, line, CommentStyle::SqlDash);
            let col_sig = normalize_signature(&clean[item[0].start..item[item.len() - 1].end], 80);
            members.push(ContractMember {
                name: col_name.to_string(),
                kind: ContractKind::Field,
                line,
                signature: col_sig,
                doc,
            });
        }
    }
    (members, sig_end)
}

fn scan_references_in_slice(slice: &[SqlToken], table_refs: &mut BTreeSet<String>) {
    let mut i = 0usize;
    while i < slice.len() {
        if is_kw(slice, i, "REFERENCES") {
            if let Some((tbl, _, next)) = read_qualified_ident(slice, i + 1) {
                table_refs.insert(tbl);
                i = next;
                continue;
            }
        }
        i += 1;
    }
}

fn scan_query_table_refs(
    tokens: &[SqlToken],
    ctes: &mut BTreeSet<String>,
    table_refs: &mut BTreeSet<String>,
    read_tables: &mut BTreeSet<String>,
    write_tables: &mut BTreeSet<String>,
) {
    let mut i = 0usize;
    if is_kw(tokens, i, "WITH") {
        i += 1;
        if is_kw(tokens, i, "RECURSIVE") {
            i += 1;
        }
        while i < tokens.len() {
            let Some(cte_name) = ident_name(&tokens[i]) else { break; };
            let mut p = i + 1;
            if tokens.get(p).is_some_and(|t| t.kind == SqlTokKind::LParen) {
                if let Some(close) = find_matching_rparen(tokens, p) {
                    p = close + 1;
                }
            }
            if !is_kw(tokens, p, "AS") {
                break;
            }
            ctes.insert(cte_name.to_ascii_lowercase());
            p += 1;
            if is_any_kw(tokens, p, &["MATERIALIZED", "NOT"]) {
                p += 1;
                if is_kw(tokens, p, "MATERIALIZED") {
                    p += 1;
                }
            }
            if tokens.get(p).is_some_and(|t| t.kind == SqlTokKind::LParen) {
                if let Some(close) = find_matching_rparen(tokens, p) {
                    scan_query_table_refs(&tokens[p + 1..close], ctes, table_refs, read_tables, write_tables);
                    p = close + 1;
                }
            }
            if tokens.get(p).is_some_and(|t| t.kind == SqlTokKind::Comma) {
                i = p + 1;
            } else {
                i = p;
                break;
            }
        }
    }

    while i < tokens.len() {
        let matched = if is_any_kw(tokens, i, &["FROM", "JOIN"]) {
            let is_delete_from = is_kw(tokens, i, "FROM") && i > 0 && is_kw(tokens, i - 1, "DELETE");
            let next = skip_only(tokens, i + 1);
            let rw = if is_delete_from { &mut *write_tables } else { &mut *read_tables };
            read_non_cte_table(tokens, next, ctes, table_refs, Some(rw))
        } else if is_kw(tokens, i, "INTO") && i > 0 && is_any_kw(tokens, i - 1, &["INSERT", "REPLACE", "IGNORE", "ABORT", "FAIL", "ROLLBACK"]) {
            read_non_cte_table(tokens, i + 1, ctes, table_refs, Some(write_tables))
        } else if is_kw(tokens, i, "UPDATE")
            && !is_any_kw(tokens, i.saturating_sub(1), &["ON", "BEFORE", "AFTER", "OF"])
            && !is_any_kw(tokens, i + 1, &["ON", "OF"])
        {
            let mut next = i + 1;
            if is_kw(tokens, next, "OR") {
                next += 2;
            }
            let next = skip_only(tokens, next);
            read_non_cte_table(tokens, next, ctes, table_refs, Some(write_tables))
        } else if is_kw(tokens, i, "REFERENCES")
            || (is_kw(tokens, i, "ON") && !is_any_kw(tokens, i + 1, &["UPDATE", "DELETE"]) && looks_like_ddl_on(tokens, i))
        {
            read_non_cte_table(tokens, i + 1, ctes, table_refs, None)
        } else if is_kw(tokens, i, "TABLE") && i > 0 && is_any_kw(tokens, i - 1, &["ALTER", "DROP", "TRUNCATE", "EXISTS"]) {
            let mut next = skip_if_exists(tokens, i + 1);
            next = skip_only(tokens, next);
            read_non_cte_table(tokens, next, ctes, table_refs, Some(write_tables))
        } else if is_kw(tokens, i, "TRUNCATE") && !is_kw(tokens, i + 1, "TABLE") {
            read_non_cte_table(tokens, skip_only(tokens, i + 1), ctes, table_refs, Some(write_tables))
        } else if is_kw(tokens, i, "VIEW") && i > 0 && is_kw(tokens, i - 1, "DROP") {
            read_non_cte_table(tokens, skip_if_exists(tokens, i + 1), ctes, table_refs, None)
        } else {
            None
        };
        if let Some(next_pos) = matched {
            i = next_pos;
        } else {
            i += 1;
        }
    }
}

fn read_non_cte_table(
    tokens: &[SqlToken],
    pos: usize,
    ctes: &BTreeSet<String>,
    table_refs: &mut BTreeSet<String>,
    rw_target: Option<&mut BTreeSet<String>>,
) -> Option<usize> {
    if tokens.get(pos).is_some_and(|t| t.kind == SqlTokKind::LParen) {
        return None;
    }
    let (tbl, _, next) = read_qualified_ident(tokens, pos)?;
    if !ctes.contains(&tbl) && !is_sql_non_table_kw(&tbl) {
        table_refs.insert(tbl.clone());
        if let Some(target) = rw_target {
            target.insert(tbl);
        }
    }
    Some(next)
}

fn looks_like_ddl_on(tokens: &[SqlToken], on_pos: usize) -> bool {
    tokens[..on_pos]
        .iter()
        .take(8)
        .any(|t| matches!(&t.kind, SqlTokKind::Ident { text, quoted: false } if text.eq_ignore_ascii_case("TRIGGER") || text.eq_ignore_ascii_case("INDEX")))
}

fn looks_like_sql_statement(tokens: &[SqlToken]) -> bool {
    if tokens.len() < 2 {
        return false;
    }
    let Some(first) = unquoted_kw(tokens.first()) else {
        return false;
    };
    match first {
        "INSERT" => find_kw_pos(tokens, 1, "INTO").is_some_and(|p| p <= 3 && read_qualified_ident(tokens, p + 1).is_some()),
        "REPLACE" => is_kw(tokens, 1, "INTO") && read_qualified_ident(tokens, 2).is_some(),
        "UPDATE" => {
            let p = if is_kw(tokens, 1, "OR") { 3 } else { 1 };
            read_qualified_ident(tokens, p).is_some() && find_kw_pos(tokens, p + 1, "SET").is_some()
        }
        "DELETE" => is_kw(tokens, 1, "FROM") && read_qualified_ident(tokens, 2).is_some(),
        "CREATE" => tokens[1..].iter().take(5).any(|t| {
            matches!(&t.kind, SqlTokKind::Ident { text, quoted: false } if matches!(text.to_ascii_uppercase().as_str(), "TABLE" | "VIEW" | "INDEX" | "TRIGGER"))
        }),
        "ALTER" => is_kw(tokens, 1, "TABLE") && read_qualified_ident(tokens, skip_only(tokens, skip_if_exists(tokens, 2))).is_some(),
        "DROP" => matches!(unquoted_kw(tokens.get(1)), Some("TABLE" | "VIEW" | "INDEX" | "TRIGGER")) && read_qualified_ident(tokens, skip_if_exists(tokens, 2)).is_some(),
        "TRUNCATE" => {
            let p = if is_kw(tokens, 1, "TABLE") { 2 } else { 1 };
            read_qualified_ident(tokens, skip_only(tokens, p)).is_some()
        }
        "PRAGMA" => ident_name(&tokens[1]).is_some(),
        "WITH" => {
            let p = if is_kw(tokens, 1, "RECURSIVE") { 2 } else { 1 };
            ident_name(tokens.get(p).unwrap_or(&tokens[0])).is_some() && find_kw_pos(tokens, p + 1, "AS").is_some()
        }
        "SELECT" => {
            let Some(from_pos) = find_kw_pos(tokens, 1, "FROM") else {
                return false;
            };
            if from_pos == 1 {
                return false;
            }
            let has_target = read_qualified_ident(tokens, from_pos + 1).is_some()
                || tokens.get(from_pos + 1).is_some_and(|t| t.kind == SqlTokKind::LParen);
            if !has_target {
                return false;
            }
            tokens[1..].iter().any(|t| match &t.kind {
                SqlTokKind::Comma | SqlTokKind::LParen | SqlTokKind::Dot | SqlTokKind::Semi => true,
                SqlTokKind::Other(c) => matches!(c, '*' | '@' | '$' | '?' | '='),
                SqlTokKind::Ident { text, quoted: false } => matches!(
                    text.to_ascii_uppercase().as_str(),
                    "DISTINCT" | "WHERE" | "JOIN" | "INNER" | "LEFT" | "RIGHT" | "CROSS" | "ORDER" | "GROUP" | "LIMIT" | "HAVING" | "UNION" | "OFFSET" | "RETURNING" | "AS"
                ),
                _ => false,
            })
        }
        _ => false,
    }
}
