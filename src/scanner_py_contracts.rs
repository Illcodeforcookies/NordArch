use crate::schema::{
    extract_first_doc_line, extract_preceding_comment, normalize_signature, sort_contracts,
    CommentStyle, ContractItem, ContractKind, ContractMember, LineIndex,
};
use rustpython_parser::ast::{self, Ranged};
use std::collections::BTreeSet;

pub(super) fn extract_py_contracts(
    source: &str,
    suite: &[ast::Stmt],
    dunder_all: Option<&BTreeSet<String>>,
) -> Vec<ContractItem> {
    let index = LineIndex::from_source(source);
    let mut out = Vec::new();

    for stmt in suite {
        match stmt {
            ast::Stmt::FunctionDef(f) => {
                let name = f.name.as_str();
                if !is_py_public(name, dunder_all, false) {
                    continue;
                }
                let start = f.range.start().to_usize();
                let body_start = f.body.first().map(|s| s.range().start().to_usize()).unwrap_or(f.range.end().to_usize());
                let line = index.line_of_byte(start);
                let sig = extract_header_sig(source, start, body_start);
                let doc = extract_body_or_comment_doc(&index, &f.body, line);
                out.push(ContractItem {
                    name: name.to_string(),
                    kind: ContractKind::Function,
                    line,
                    signature: sig,
                    doc,
                    members: Vec::new(),
                });
            }
            ast::Stmt::AsyncFunctionDef(f) => {
                let name = f.name.as_str();
                if !is_py_public(name, dunder_all, false) {
                    continue;
                }
                let start = f.range.start().to_usize();
                let body_start = f.body.first().map(|s| s.range().start().to_usize()).unwrap_or(f.range.end().to_usize());
                let line = index.line_of_byte(start);
                let sig = extract_header_sig(source, start, body_start);
                let doc = extract_body_or_comment_doc(&index, &f.body, line);
                out.push(ContractItem {
                    name: name.to_string(),
                    kind: ContractKind::Function,
                    line,
                    signature: sig,
                    doc,
                    members: Vec::new(),
                });
            }
            ast::Stmt::ClassDef(c) => {
                let name = c.name.as_str();
                if !is_py_public(name, dunder_all, false) {
                    continue;
                }
                let start = c.range.start().to_usize();
                let body_start = c.body.first().map(|s| s.range().start().to_usize()).unwrap_or(c.range.end().to_usize());
                let line = index.line_of_byte(start);
                let sig = extract_header_sig(source, start, body_start);
                let doc = extract_body_or_comment_doc(&index, &c.body, line);
                let members = extract_class_members(source, &index, &c.body);
                out.push(ContractItem {
                    name: name.to_string(),
                    kind: ContractKind::Class,
                    line,
                    signature: sig,
                    doc,
                    members,
                });
            }
            ast::Stmt::TypeAlias(ta) => {
                if let ast::Expr::Name(n) = ta.name.as_ref() {
                    let name = n.id.as_str();
                    if is_py_public(name, dunder_all, false) {
                        let start = ta.range.start().to_usize();
                        let end = ta.range.end().to_usize();
                        let line = index.line_of_byte(start);
                        let sig = normalize_signature(source.get(start..end).unwrap_or(name), 160);
                        let doc = extract_preceding_comment(&index, line, CommentStyle::Hash);
                        out.push(ContractItem {
                            name: name.to_string(),
                            kind: ContractKind::Type,
                            line,
                            signature: sig,
                            doc,
                            members: Vec::new(),
                        });
                    }
                }
            }
            ast::Stmt::AnnAssign(a) => {
                if let ast::Expr::Name(n) = a.target.as_ref() {
                    let name = n.id.as_str();
                    if name != "__all__" && is_py_public(name, dunder_all, false) {
                        let start = a.range.start().to_usize();
                        let end = a.range.end().to_usize();
                        let line = index.line_of_byte(start);
                        let sig = normalize_signature(source.get(start..end).unwrap_or(name), 140);
                        let doc = extract_preceding_comment(&index, line, CommentStyle::Hash);
                        out.push(ContractItem {
                            name: name.to_string(),
                            kind: ContractKind::Const,
                            line,
                            signature: sig,
                            doc,
                            members: Vec::new(),
                        });
                    }
                }
            }
            ast::Stmt::Assign(a) => {
                let start = a.range.start().to_usize();
                let end = a.range.end().to_usize();
                let line = index.line_of_byte(start);
                let sig = normalize_signature(source.get(start..end).unwrap_or(""), 140);
                let doc = extract_preceding_comment(&index, line, CommentStyle::Hash);
                for target in &a.targets {
                    if let ast::Expr::Name(n) = target {
                        let name = n.id.as_str();
                        if name != "__all__" && is_py_public(name, dunder_all, false) {
                            out.push(ContractItem {
                                name: name.to_string(),
                                kind: ContractKind::Const,
                                line,
                                signature: if sig.is_empty() { name.to_string() } else { sig.clone() },
                                doc: doc.clone(),
                                members: Vec::new(),
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }

    sort_contracts(&mut out);
    out
}

fn extract_class_members(
    source: &str,
    index: &LineIndex<'_>,
    body: &[ast::Stmt],
) -> Vec<ContractMember> {
    let mut members = Vec::new();
    for stmt in body {
        match stmt {
            ast::Stmt::FunctionDef(f) => {
                let name = f.name.as_str();
                if !is_py_public(name, None, true) {
                    continue;
                }
                let start = f.range.start().to_usize();
                let body_start = f.body.first().map(|s| s.range().start().to_usize()).unwrap_or(f.range.end().to_usize());
                let line = index.line_of_byte(start);
                let kind = if has_property_decorator(&f.decorator_list) {
                    ContractKind::Property
                } else {
                    ContractKind::Method
                };
                members.push(ContractMember {
                    name: name.to_string(),
                    kind,
                    line,
                    signature: extract_header_sig(source, start, body_start),
                    doc: extract_body_or_comment_doc(index, &f.body, line),
                });
            }
            ast::Stmt::AsyncFunctionDef(f) => {
                let name = f.name.as_str();
                if !is_py_public(name, None, true) {
                    continue;
                }
                let start = f.range.start().to_usize();
                let body_start = f.body.first().map(|s| s.range().start().to_usize()).unwrap_or(f.range.end().to_usize());
                let line = index.line_of_byte(start);
                let kind = if has_property_decorator(&f.decorator_list) {
                    ContractKind::Property
                } else {
                    ContractKind::Method
                };
                members.push(ContractMember {
                    name: name.to_string(),
                    kind,
                    line,
                    signature: extract_header_sig(source, start, body_start),
                    doc: extract_body_or_comment_doc(index, &f.body, line),
                });
            }
            ast::Stmt::AnnAssign(a) => {
                if let ast::Expr::Name(n) = a.target.as_ref() {
                    let name = n.id.as_str();
                    if is_py_public(name, None, false) {
                        let start = a.range.start().to_usize();
                        let end = a.range.end().to_usize();
                        let line = index.line_of_byte(start);
                        members.push(ContractMember {
                            name: name.to_string(),
                            kind: ContractKind::Field,
                            line,
                            signature: normalize_signature(source.get(start..end).unwrap_or(name), 120),
                            doc: extract_preceding_comment(index, line, CommentStyle::Hash),
                        });
                    }
                }
            }
            ast::Stmt::Assign(a) => {
                let start = a.range.start().to_usize();
                let end = a.range.end().to_usize();
                let line = index.line_of_byte(start);
                let sig = normalize_signature(source.get(start..end).unwrap_or(""), 120);
                for target in &a.targets {
                    if let ast::Expr::Name(n) = target {
                        let name = n.id.as_str();
                        if is_py_public(name, None, false) {
                            members.push(ContractMember {
                                name: name.to_string(),
                                kind: ContractKind::Field,
                                line,
                                signature: if sig.is_empty() { name.to_string() } else { sig.clone() },
                                doc: extract_preceding_comment(index, line, CommentStyle::Hash),
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    members
}

fn is_py_public(name: &str, dunder_all: Option<&BTreeSet<String>>, allow_init: bool) -> bool {
    if name.is_empty() {
        return false;
    }
    if let Some(all) = dunder_all {
        return all.contains(name);
    }
    if allow_init && name == "__init__" {
        return true;
    }
    !name.starts_with('_')
}

fn has_property_decorator(decs: &[ast::Expr]) -> bool {
    decs.iter().any(|d| match d {
        ast::Expr::Name(n) => n.id.as_str() == "property",
        ast::Expr::Attribute(a) => a.attr.as_str() == "property",
        _ => false,
    })
}

fn extract_body_or_comment_doc(
    index: &LineIndex<'_>,
    body: &[ast::Stmt],
    decl_line: usize,
) -> Option<String> {
    if let Some(ast::Stmt::Expr(expr)) = body.first() {
        if let ast::Expr::Constant(c) = expr.value.as_ref() {
            if let ast::Constant::Str(s) = &c.value {
                if let Some(line) = extract_first_doc_line(s.as_str()) {
                    return Some(line);
                }
            }
        }
    }
    extract_preceding_comment(index, decl_line, CommentStyle::Hash)
}

fn extract_header_sig(source: &str, start: usize, body_start: usize) -> String {
    let end = find_header_colon(source, start, body_start).unwrap_or(body_start);
    let raw = source.get(start..end).unwrap_or("");
    normalize_signature(raw, 160)
}

fn find_header_colon(source: &str, start: usize, limit: usize) -> Option<usize> {
    let slice = source.get(start..limit)?;
    let bytes = slice.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'#' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => return Some(start + i),
            _ => {}
        }
        i += 1;
    }
    None
}
