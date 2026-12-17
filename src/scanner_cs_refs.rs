use super::scanner_cs_lexer::{CsTokKind, CsToken};
use std::collections::BTreeSet;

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
            CsTokKind::Semi | CsTokKind::LBrace | CsTokKind::RBrace => return open,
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
