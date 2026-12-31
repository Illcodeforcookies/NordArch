use super::scanner_cs_lexer::{CsTokKind, CsToken};
use crate::schema::normalize_ref_idents;
use std::collections::BTreeSet;

pub(super) fn extract_cs_refs_from_imports(imports: &BTreeSet<String>) -> Vec<String> {
    let mut raw = Vec::new();
    for imp in imports {
        if let Some(name) = imp
            .strip_prefix("type::")
            .or_else(|| imp.strip_prefix("call::"))
        {
            raw.push(name.to_string());
        } else if let Some(q) = imp.strip_prefix("ref::") {
            if let Some(last) = q.rsplit('.').next() {
                raw.push(last.to_string());
            }
        }
    }
    normalize_ref_idents(raw)
}

pub(super) const TEST_ATTRS: &[&str] = &[
    "Fact",
    "Theory",
    "Test",
    "TestCase",
    "TestCaseSource",
    "TestMethod",
    "DataTestMethod",
    "TestClass",
    "TestFixture",
];

pub(super) const CS_KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "base", "bool", "break", "byte", "case", "catch", "char",
    "checked", "class", "const", "continue", "decimal", "default", "delegate", "do", "double",
    "else", "enum", "event", "explicit", "extern", "false", "file", "finally", "fixed", "float",
    "for", "foreach", "global", "goto", "if", "implicit", "in", "int", "interface", "internal",
    "is", "lock", "long", "namespace", "new", "nint", "nuint", "null", "object", "operator", "out",
    "override", "params", "partial", "private", "protected", "public", "readonly", "record", "ref",
    "required", "return", "sbyte", "scoped", "sealed", "short", "sizeof", "stackalloc", "static",
    "string", "struct", "switch", "this", "throw", "true", "try", "typeof", "uint", "ulong",
    "unchecked", "unsafe", "ushort", "using", "var", "virtual", "void", "volatile", "when",
    "where", "while", "yield", "nameof", "dynamic", "notnull", "unmanaged", "get", "set", "init",
    "value", "add", "remove", "and", "or", "not",
];

pub(super) fn is_cs_keyword(ident: &str) -> bool {
    CS_KEYWORDS.contains(&ident)
}

pub(super) fn ident_text_at(tokens: &[CsToken], idx: usize) -> Option<&str> {
    match &tokens.get(idx)?.kind {
        CsTokKind::Ident { text, .. } => Some(text.as_str()),
        _ => None,
    }
}

pub(super) fn is_verbatim_at(tokens: &[CsToken], idx: usize) -> bool {
    matches!(
        tokens.get(idx).map(|t| &t.kind),
        Some(CsTokKind::Ident { verbatim: true, .. })
    )
}

pub(super) fn kw_at(tokens: &[CsToken], idx: usize) -> Option<&str> {
    match &tokens.get(idx)?.kind {
        CsTokKind::Ident {
            text,
            verbatim: false,
        } => Some(text.as_str()),
        _ => None,
    }
}

pub(super) fn is_kw(tokens: &[CsToken], idx: usize, kw: &str) -> bool {
    kw_at(tokens, idx) == Some(kw)
}

pub(super) fn find_matching(
    tokens: &[CsToken],
    open: usize,
    limit: usize,
    open_k: &CsTokKind,
    close_k: &CsTokKind,
) -> usize {
    let mut depth = 0usize;
    for (i, tok) in tokens.iter().enumerate().take(limit).skip(open) {
        if &tok.kind == open_k {
            depth += 1;
        } else if &tok.kind == close_k {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return i;
            }
        }
    }
    limit.saturating_sub(1)
}

pub(super) fn skip_balanced_angles(tokens: &[CsToken], open: usize, limit: usize) -> usize {
    let mut depth = 0isize;
    let mut i = open;
    while i < limit {
        match tokens[i].kind {
            CsTokKind::Lt => depth += 1,
            CsTokKind::Gt => {
                depth -= 1;
                if depth <= 0 {
                    return i + 1;
                }
            }
            CsTokKind::Semi | CsTokKind::LBrace | CsTokKind::RBrace | CsTokKind::EqArrow => {
                return open;
            }
            _ => {}
        }
        i += 1;
    }
    open
}

pub(super) fn read_qualified_name(
    tokens: &[CsToken],
    start: usize,
    limit: usize,
) -> Option<(String, usize)> {
    let mut cursor = start;
    if cursor + 1 < limit
        && is_kw(tokens, cursor, "global")
        && matches!(tokens[cursor + 1].kind, CsTokKind::ColonColon)
    {
        cursor += 2;
    }
    let first = ident_text_at(tokens, cursor)?;
    if is_cs_keyword(first) && !is_verbatim_at(tokens, cursor) {
        return None;
    }
    let mut parts = vec![first.to_string()];
    cursor += 1;
    while cursor + 1 < limit
        && matches!(
            tokens[cursor].kind,
            CsTokKind::Dot | CsTokKind::ColonColon
        )
    {
        let Some(next_id) = ident_text_at(tokens, cursor + 1) else {
            break;
        };
        parts.push(next_id.to_string());
        cursor += 2;
    }
    Some((parts.join("."), cursor))
}

pub(super) fn scan_tokens_for_refs(
    tokens: &[CsToken],
    start: usize,
    end: usize,
    imports: &mut BTreeSet<String>,
) {
    let mut i = start;
    while i < end {
        if matches!(tokens[i].kind, CsTokKind::Dot) {
            if let Some(name) = ident_text_at(tokens, i + 1) {
                let mut after = i + 2;
                if after < end && matches!(tokens[after].kind, CsTokKind::Lt) {
                    after = skip_balanced_angles(tokens, after, end);
                }
                if after < end && matches!(tokens[after].kind, CsTokKind::LParen) {
                    imports.insert(format!("call::{name}"));
                }
            }
            i += 1;
            continue;
        }

        if let Some((qname, after)) = read_qualified_name(tokens, i, end) {
            if qname.contains('.') {
                imports.insert(format!("ref::{qname}"));
                if let Some(first) = qname.split('.').next() {
                    if !is_cs_keyword(first) {
                        imports.insert(format!("type::{first}"));
                    }
                }
                if after < end && matches!(tokens[after].kind, CsTokKind::LParen) {
                    if let Some(last) = qname.rsplit('.').next() {
                        imports.insert(format!("call::{last}"));
                    }
                }
            } else if !is_cs_keyword(&qname) {
                imports.insert(format!("type::{qname}"));
            }
            i = after;
            continue;
        }
        i += 1;
    }
}

pub(super) fn skip_declaration_after_attrs(tokens: &[CsToken], pos: &mut usize, limit: usize) {
    while *pos < limit {
        match tokens[*pos].kind {
            CsTokKind::LBrace => {
                let end = find_matching(tokens, *pos, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
                *pos = (end + 1).min(limit);
                return;
            }
            CsTokKind::Semi => {
                *pos += 1;
                return;
            }
            CsTokKind::LParen => {
                let end = find_matching(tokens, *pos, limit, &CsTokKind::LParen, &CsTokKind::RParen);
                *pos = (end + 1).min(limit);
            }
            CsTokKind::LBracket => {
                let end = find_matching(tokens, *pos, limit, &CsTokKind::LBracket, &CsTokKind::RBracket);
                *pos = (end + 1).min(limit);
            }
            _ => *pos += 1,
        }
    }
}

pub(super) fn find_stmt_end(tokens: &[CsToken], start: usize, limit: usize) -> usize {
    let mut p = start;
    while p < limit {
        match tokens[p].kind {
            CsTokKind::Semi => return p + 1,
            CsTokKind::LBrace => {
                return find_matching(tokens, p, limit, &CsTokKind::LBrace, &CsTokKind::RBrace) + 1
            }
            _ => p += 1,
        }
    }
    limit
}

pub(super) fn extract_static_member_name<'a>(
    tokens: &'a [CsToken],
    header_start: usize,
    header_end: usize,
) -> Option<&'a str> {
    let mut last_ident: Option<&'a str> = None;
    for i in header_start..header_end {
        if matches!(
            tokens[i].kind,
            CsTokKind::LParen | CsTokKind::Lt | CsTokKind::Eq | CsTokKind::EqArrow
        ) {
            break;
        }
        if let Some(id) = ident_text_at(tokens, i) {
            last_ident = Some(id);
        }
    }
    last_ident
}

pub(super) fn detect_extension_method_name(
    tokens: &[CsToken],
    header_start: usize,
    header_end: usize,
) -> Option<&str> {
    for i in header_start..header_end {
        if !matches!(tokens[i].kind, CsTokKind::LParen) {
            continue;
        }
        if i + 1 < header_end && is_kw(tokens, i + 1, "this") {
            let mut name_idx = i.saturating_sub(1);
            if name_idx > header_start && matches!(tokens[name_idx].kind, CsTokKind::Gt) {
                let mut depth = 1isize;
                while name_idx > header_start && depth > 0 {
                    name_idx -= 1;
                    match tokens[name_idx].kind {
                        CsTokKind::Gt => depth += 1,
                        CsTokKind::Lt => depth -= 1,
                        _ => {}
                    }
                }
                name_idx = name_idx.saturating_sub(1);
            }
            return ident_text_at(tokens, name_idx);
        }
        break;
    }
    None
}

pub(super) fn advance_namespace_body(
    tokens: &[CsToken],
    pos: &mut usize,
    limit: usize,
) -> Option<usize> {
    *pos += 1;
    while *pos < limit
        && !matches!(tokens[*pos].kind, CsTokKind::Semi | CsTokKind::LBrace)
    {
        *pos += 1;
    }
    if *pos < limit && matches!(tokens[*pos].kind, CsTokKind::Semi) {
        *pos += 1;
        None
    } else if *pos < limit && matches!(tokens[*pos].kind, CsTokKind::LBrace) {
        let end = find_matching(tokens, *pos, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
        *pos += 1;
        Some(end)
    } else {
        None
    }
}

pub(super) fn skip_attrs_check_test(tokens: &[CsToken], pos: &mut usize, limit: usize) -> bool {
    let mut is_test = false;
    while *pos < limit && matches!(tokens[*pos].kind, CsTokKind::LBracket) {
        let end_br = find_matching(tokens, *pos, limit, &CsTokKind::LBracket, &CsTokKind::RBracket);
        let mut inner = *pos + 1;
        let is_target_attr = inner + 1 < end_br
            && matches!(tokens[inner + 1].kind, CsTokKind::Colon)
            && matches!(ident_text_at(tokens, inner), Some("assembly" | "module" | "return"));
        if !is_target_attr {
            while inner < end_br {
                if let Some((qname, after)) = read_qualified_name(tokens, inner, end_br) {
                    let last = qname.rsplit('.').next().unwrap_or(&qname);
                    let stripped = last.strip_suffix("Attribute").unwrap_or(last);
                    if TEST_ATTRS.contains(&stripped) {
                        is_test = true;
                    }
                    inner = after;
                } else {
                    inner += 1;
                }
            }
        }
        *pos = (end_br + 1).min(limit);
    }
    is_test
}

pub(super) fn parse_attribute_lists_refs(
    tokens: &[CsToken],
    pos: &mut usize,
    limit: usize,
    imports: &mut BTreeSet<String>,
) -> Option<bool> {
    if !matches!(tokens.get(*pos).filter(|_| *pos < limit).map(|t| &t.kind), Some(CsTokKind::LBracket)) {
        return None;
    }
    let mut is_test = false;
    while matches!(tokens.get(*pos).filter(|_| *pos < limit).map(|t| &t.kind), Some(CsTokKind::LBracket)) {
        let end_br = find_matching(tokens, *pos, limit, &CsTokKind::LBracket, &CsTokKind::RBracket);
        let mut inner_pos = *pos + 1;
        let is_target_attr = inner_pos + 1 < end_br
            && matches!(tokens[inner_pos + 1].kind, CsTokKind::Colon)
            && matches!(ident_text_at(tokens, inner_pos), Some("assembly" | "module" | "return"));
        if !is_target_attr {
            while inner_pos < end_br {
                if let Some((qname, after)) = read_qualified_name(tokens, inner_pos, end_br) {
                    let last = qname.rsplit('.').next().unwrap_or(&qname);
                    let stripped = last.strip_suffix("Attribute").unwrap_or(last);
                    if TEST_ATTRS.contains(&stripped) {
                        is_test = true;
                    } else if !is_test {
                        if qname.contains('.') {
                            imports.insert(format!("ref::{qname}"));
                        } else {
                            imports.insert(format!("type::{qname}"));
                            if !qname.ends_with("Attribute") {
                                imports.insert(format!("type::{qname}Attribute"));
                            }
                        }
                    }
                    inner_pos = after;
                    if inner_pos < end_br && matches!(tokens[inner_pos].kind, CsTokKind::LParen) {
                        let end_p = find_matching(tokens, inner_pos, end_br, &CsTokKind::LParen, &CsTokKind::RParen);
                        if !is_test {
                            scan_tokens_for_refs(tokens, inner_pos + 1, end_p, imports);
                        }
                        inner_pos = (end_p + 1).min(end_br);
                    }
                } else {
                    inner_pos += 1;
                }
                if inner_pos < end_br && matches!(tokens[inner_pos].kind, CsTokKind::Comma) {
                    inner_pos += 1;
                }
            }
        }
        *pos = (end_br + 1).min(limit);
    }
    Some(is_test)
}

pub(super) fn extract_delegate_name(tokens: &[CsToken], start: usize, end_stmt: usize) -> Option<String> {
    let mut scan_i = start;
    let mut last_ident: Option<String> = None;
    while scan_i < end_stmt
        && !matches!(tokens[scan_i].kind, CsTokKind::LParen | CsTokKind::Lt | CsTokKind::Semi)
    {
        if let Some(id) = ident_text_at(tokens, scan_i) {
            last_ident = Some(id.to_string());
        }
        scan_i += 1;
    }
    last_ident
}
