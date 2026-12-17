use crate::schema::{normalize_rel_path, strip_utf8_bom, ModuleDecl, ScanError, ScanResult};
use std::collections::BTreeSet;

#[path = "scanner_cs_axaml.rs"]
mod scanner_cs_axaml;
#[path = "scanner_cs_contracts.rs"]
mod scanner_cs_contracts;
#[path = "scanner_cs_lexer.rs"]
mod scanner_cs_lexer;
#[path = "scanner_cs_proj.rs"]
mod scanner_cs_proj;
#[path = "scanner_cs_refs.rs"]
mod scanner_cs_refs;

pub use scanner_cs_axaml::scan_axaml_source;
pub use scanner_cs_proj::{parse_csproj_usings, CsProjInfo};

use scanner_cs_lexer::{lex_csharp, CsTokKind, CsToken};
use scanner_cs_refs::{
    detect_extension_method_name, extract_cs_refs_from_imports, extract_static_member_name,
    find_matching, find_stmt_end, ident_text_at, is_kw, kw_at, read_qualified_name,
    scan_tokens_for_refs, skip_balanced_angles, skip_declaration_after_attrs, TEST_ATTRS,
};

pub fn scan_csharp_source(rel_path: &str, source: &str) -> Result<ScanResult, ScanError> {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(source);
    let tokens = lex_csharp(&norm_path, clean)?;

    let mut parser = CsParser {
        tokens: &tokens,
        pos: 0,
        ns_stack: Vec::new(),
        type_stack: Vec::new(),
        imports: BTreeSet::new(),
        modules: BTreeSet::new(),
        symbols: BTreeSet::new(),
        local_symbols: BTreeSet::new(),
        ignored_test_items: 0,
    };
    parser.parse_scope(tokens.len(), true);

    let refs = extract_cs_refs_from_imports(&parser.imports);
    let imports = parser
        .imports
        .into_iter()
        .filter(|imp| {
            if let Some(ty) = imp.strip_prefix("type::") {
                !parser.local_symbols.contains(ty)
            } else {
                true
            }
        })
        .collect();

    let contracts = scanner_cs_contracts::extract_cs_contracts(clean, &tokens);
    Ok(ScanResult {
        path: norm_path,
        language: "csharp".to_string(),
        imports,
        reexports: Vec::new(),
        modules: parser.modules.into_iter().collect(),
        symbols: parser.symbols.into_iter().collect(),
        contracts,
        refs,
        ignored_test_items: parser.ignored_test_items,
    })
}

struct CsParser<'a> {
    tokens: &'a [CsToken],
    pos: usize,
    ns_stack: Vec<String>,
    type_stack: Vec<String>,
    imports: BTreeSet<String>,
    modules: BTreeSet<ModuleDecl>,
    symbols: BTreeSet<String>,
    local_symbols: BTreeSet<String>,
    ignored_test_items: usize,
}

impl<'a> CsParser<'a> {
    fn peek(&self, limit: usize) -> Option<&'a CsToken> {
        if self.pos < limit {
            self.tokens.get(self.pos)
        } else {
            None
        }
    }

    fn current_ns(&self) -> String {
        self.ns_stack.join(".")
    }

    fn record_ns(&mut self, ns: &str) {
        if !ns.is_empty() {
            self.modules.insert(ModuleDecl {
                name: ns.to_string(),
                is_pub: true,
                path_attr: Some("cs_ns".to_string()),
            });
        }
    }

    fn record_symbol(&mut self, name: &str) {
        if !name.is_empty() && name != "_" {
            self.symbols.insert(name.to_string());
            self.local_symbols.insert(name.to_string());
        }
    }

    fn parse_scope(&mut self, limit: usize, allow_directives: bool) {
        let saved_ns_len = self.ns_stack.len();
        while self.pos < limit {
            let Some(tok) = self.peek(limit) else {
                break;
            };
            if matches!(tok.kind, CsTokKind::Semi) {
                self.pos += 1;
                continue;
            }
            if allow_directives && self.try_parse_using_directive(limit) {
                continue;
            }
            if allow_directives && self.is_kw(self.pos, "namespace") {
                self.parse_namespace(limit);
                continue;
            }
            if let Some(is_test) = self.try_parse_attribute_lists(limit) {
                if is_test {
                    self.ignored_test_items += 1;
                    self.skip_declaration_after_attrs(limit);
                    continue;
                }
            }
            if self.try_parse_type_or_member(limit, true) {
                continue;
            }
            // Top-level sats/uttryck (t.ex. `using var`, metodanrop)
            let stmt_end = self.find_stmt_end(limit);
            let start = self.pos;
            self.pos = stmt_end;
            self.scan_tokens_for_refs(start, stmt_end);
        }
        self.ns_stack.truncate(saved_ns_len);
    }

    fn try_parse_using_directive(&mut self, limit: usize) -> bool {
        let mut cursor = self.pos;
        let is_global = self.is_kw(cursor, "global");
        if is_global {
            cursor += 1;
        }
        if !self.is_kw(cursor, "using") {
            return false;
        }
        cursor += 1;
        if cursor >= limit {
            return false;
        }

        // `using (` eller `using var` är resurshantering, aldrig namespace-using.
        if matches!(self.tokens[cursor].kind, CsTokKind::LParen) || self.is_kw(cursor, "var") {
            return false;
        }

        let is_static = self.is_kw(cursor, "static");
        if is_static {
            cursor += 1;
        }

        // Kolla `using Alias = Target;`
        let mut alias_name: Option<String> = None;
        if !is_static {
            if let Some(ident) = self.ident_text_at(cursor) {
                if cursor + 1 < limit && matches!(self.tokens[cursor + 1].kind, CsTokKind::Eq) {
                    alias_name = Some(ident.to_string());
                    cursor += 2;
                }
            }
        }

        let Some((qname, end_pos)) = self.read_qualified_name(cursor, limit) else {
            return false;
        };
        if end_pos >= limit || !matches!(self.tokens[end_pos].kind, CsTokKind::Semi) {
            return false;
        }

        let prefix = if is_global { "global_" } else { "" };
        if let Some(alias) = alias_name {
            self.imports.insert(format!("{prefix}alias::{alias}={qname}"));
        } else if is_static {
            self.imports.insert(format!("{prefix}static::{qname}"));
        } else {
            self.imports.insert(format!("{prefix}using::{qname}"));
        }
        self.pos = end_pos + 1;
        true
    }

    fn parse_namespace(&mut self, limit: usize) {
        self.pos += 1; // hoppa över `namespace`
        let Some((ns_name, after_name)) = self.read_qualified_name(self.pos, limit) else {
            self.pos = self.pos.min(limit);
            return;
        };
        self.pos = after_name;
        self.ns_stack.push(ns_name);
        let full_ns = self.current_ns();
        self.record_ns(&full_ns);

        if matches!(self.peek(limit).map(|t| &t.kind), Some(CsTokKind::Semi)) {
            self.pos += 1;
            return;
        }
        if matches!(self.peek(limit).map(|t| &t.kind), Some(CsTokKind::LBrace)) {
            let block_end = self.find_matching_brace(self.pos, limit);
            self.pos += 1; // hoppa över `{`
            self.parse_scope(block_end, true);
            self.pos = (block_end + 1).min(limit);
            self.ns_stack.pop();
        }
    }

    fn try_parse_attribute_lists(&mut self, limit: usize) -> Option<bool> {
        if !matches!(self.peek(limit).map(|t| &t.kind), Some(CsTokKind::LBracket)) {
            return None;
        }
        let mut is_test = false;
        while matches!(self.peek(limit).map(|t| &t.kind), Some(CsTokKind::LBracket)) {
            let end_br = self.find_matching_bracket(self.pos, limit);
            let inner_start = self.pos + 1;
            let mut inner_pos = inner_start;
            // Hoppa över ev. target specifier (`assembly:`, `return:`)
            let is_target_attr = inner_pos + 1 < end_br
                && matches!(self.tokens[inner_pos + 1].kind, CsTokKind::Colon)
                && matches!(
                    self.ident_text_at(inner_pos),
                    Some("assembly" | "module" | "return")
                );
            if !is_target_attr {
                while inner_pos < end_br {
                    if let Some((qname, after)) = self.read_qualified_name(inner_pos, end_br) {
                        let last = qname.rsplit('.').next().unwrap_or(&qname);
                        let stripped = last.strip_suffix("Attribute").unwrap_or(last);
                        if TEST_ATTRS.contains(&stripped) {
                            is_test = true;
                        } else if !is_test {
                            if qname.contains('.') {
                                self.imports.insert(format!("ref::{qname}"));
                            } else {
                                self.imports.insert(format!("type::{qname}"));
                                if !qname.ends_with("Attribute") {
                                    self.imports.insert(format!("type::{qname}Attribute"));
                                }
                            }
                        }
                        inner_pos = after;
                        if inner_pos < end_br
                            && matches!(self.tokens[inner_pos].kind, CsTokKind::LParen)
                        {
                            let end_p = self.find_matching_paren(inner_pos, end_br);
                            if !is_test {
                                self.scan_tokens_for_refs(inner_pos + 1, end_p);
                            }
                            inner_pos = (end_p + 1).min(end_br);
                        }
                    } else {
                        inner_pos += 1;
                    }
                    if inner_pos < end_br
                        && matches!(self.tokens[inner_pos].kind, CsTokKind::Comma)
                    {
                        inner_pos += 1;
                    }
                }
            }
            self.pos = (end_br + 1).min(limit);
        }
        Some(is_test)
    }

    fn try_parse_type_or_member(&mut self, limit: usize, is_type_scope: bool) -> bool {
        let start = self.pos;
        let mut cursor = self.pos;
        let mut is_static = false;
        let mut is_partial = false;

        while cursor < limit {
            if self.is_kw(cursor, "static") {
                is_static = true;
                cursor += 1;
                continue;
            }
            if self.is_kw(cursor, "partial") {
                is_partial = true;
                cursor += 1;
                continue;
            }
            if matches!(
                self.kw_at(cursor),
                Some(
                    "public"
                        | "private"
                        | "internal"
                        | "protected"
                        | "sealed"
                        | "abstract"
                        | "readonly"
                        | "ref"
                        | "unsafe"
                        | "new"
                        | "file"
                        | "virtual"
                        | "override"
                        | "extern"
                        | "async"
                        | "required"
                        | "volatile"
                )
            ) {
                cursor += 1;
                continue;
            }
            break;
        }

        if let Some(kind) = self.kw_at(cursor) {
            if matches!(kind, "class" | "struct" | "interface" | "enum" | "record") {
                self.pos = cursor + 1;
                if kind == "record" && matches!(self.kw_at(self.pos), Some("class" | "struct")) {
                    self.pos += 1;
                }
                let mut pushed_type = false;
                if let Some(name) = self.ident_text_at(self.pos).map(str::to_string) {
                    self.record_symbol(&name);
                    if is_partial && kind != "enum" {
                        let ns = self.current_ns();
                        self.modules.insert(ModuleDecl {
                            name: format!("{ns}::{name}"),
                            is_pub: false,
                            path_attr: Some("cs_partial".to_string()),
                        });
                    }
                    self.type_stack.push(name);
                    pushed_type = true;
                    self.pos += 1;
                }
                if matches!(self.peek(limit).map(|t| &t.kind), Some(CsTokKind::Lt)) {
                    let end_gt = self.skip_balanced_angles(self.pos, limit);
                    self.scan_tokens_for_refs(self.pos, end_gt);
                    self.pos = end_gt;
                }
                // Primär konstruktor `( ... )`, baslistor `: ...`, `where ...` fram till `{` eller `;`
                let header_start = self.pos;
                while self.pos < limit
                    && !matches!(
                        self.tokens[self.pos].kind,
                        CsTokKind::LBrace | CsTokKind::Semi
                    )
                {
                    self.pos += 1;
                }
                self.scan_tokens_for_refs(header_start, self.pos);
                if matches!(self.peek(limit).map(|t| &t.kind), Some(CsTokKind::LBrace)) {
                    let body_end = self.find_matching_brace(self.pos, limit);
                    self.pos += 1;
                    self.parse_type_body(body_end);
                    self.pos = (body_end + 1).min(limit);
                } else if matches!(self.peek(limit).map(|t| &t.kind), Some(CsTokKind::Semi)) {
                    self.pos += 1;
                }
                if pushed_type {
                    self.type_stack.pop();
                }
                return true;
            }
            if kind == "delegate" {
                self.pos = cursor + 1;
                let end_stmt = self.find_stmt_end(limit);
                // Sista identifieraren före `(` eller `<` är delegatnamnet
                let mut scan_i = self.pos;
                let mut last_ident: Option<String> = None;
                while scan_i < end_stmt
                    && !matches!(
                        self.tokens[scan_i].kind,
                        CsTokKind::LParen | CsTokKind::Lt | CsTokKind::Semi
                    )
                {
                    if let Some(id) = self.ident_text_at(scan_i) {
                        last_ident = Some(id.to_string());
                    }
                    scan_i += 1;
                }
                if let Some(name) = last_ident {
                    self.record_symbol(&name);
                }
                self.scan_tokens_for_refs(self.pos, end_stmt);
                self.pos = end_stmt;
                return true;
            }
        }

        if !is_type_scope && cursor > start {
            // Vi är inne i en klasskropp: läs medlemssignatur + kropp
            self.parse_member(cursor, limit, is_static);
            return true;
        }
        false
    }

    fn parse_type_body(&mut self, limit: usize) {
        while self.pos < limit {
            if matches!(self.tokens[self.pos].kind, CsTokKind::Semi) {
                self.pos += 1;
                continue;
            }
            if let Some(is_test) = self.try_parse_attribute_lists(limit) {
                if is_test {
                    self.ignored_test_items += 1;
                    self.skip_declaration_after_attrs(limit);
                    continue;
                }
            }
            if self.try_parse_type_or_member(limit, false) {
                continue;
            }
            self.parse_member(self.pos, limit, false);
        }
    }

    fn parse_member(&mut self, header_start: usize, limit: usize, is_static: bool) {
        let mut p = header_start;
        while p < limit {
            match self.tokens[p].kind {
                CsTokKind::LBrace => {
                    self.finish_member_header(header_start, p, is_static);
                    let body_end = self.find_matching_brace(p, limit);
                    self.scan_tokens_for_refs(p + 1, body_end);
                    self.pos = (body_end + 1).min(limit);
                    return;
                }
                CsTokKind::Semi => {
                    self.finish_member_header(header_start, p, is_static);
                    self.pos = p + 1;
                    return;
                }
                CsTokKind::LParen => {
                    p = (self.find_matching_paren(p, limit) + 1).min(limit);
                }
                CsTokKind::LBracket => {
                    p = (self.find_matching_bracket(p, limit) + 1).min(limit);
                }
                _ => p += 1,
            }
        }
        self.scan_tokens_for_refs(header_start, limit);
        self.pos = limit;
    }

    fn finish_member_header(&mut self, header_start: usize, header_end: usize, is_static: bool) {
        self.scan_tokens_for_refs(header_start, header_end);
        if !is_static {
            return;
        }
        if let Some(member) =
            extract_static_member_name(self.tokens, header_start, header_end).map(str::to_string)
        {
            if !self.type_stack.is_empty() && self.type_stack.last().is_none_or(|t| t != &member) {
                let ns = self.current_ns();
                let type_joined = self.type_stack.join(".");
                let full_type = if ns.is_empty() { type_joined } else { format!("{ns}.{type_joined}") };
                self.modules.insert(ModuleDecl {
                    name: format!("{full_type}::{member}"),
                    is_pub: true,
                    path_attr: Some("cs_static_member".to_string()),
                });
            }
        }
        if let Some(method_name) =
            detect_extension_method_name(self.tokens, header_start, header_end).map(str::to_string)
        {
            self.record_symbol(&method_name);
            let ns = self.current_ns();
            self.modules.insert(ModuleDecl {
                name: format!("{ns}::{method_name}"),
                is_pub: true,
                path_attr: Some("cs_ext".to_string()),
            });
        }
    }

    fn skip_declaration_after_attrs(&mut self, limit: usize) {
        skip_declaration_after_attrs(self.tokens, &mut self.pos, limit);
    }

    fn find_stmt_end(&self, limit: usize) -> usize {
        find_stmt_end(self.tokens, self.pos, limit)
    }

    fn find_matching_brace(&self, open: usize, limit: usize) -> usize {
        find_matching(self.tokens, open, limit, &CsTokKind::LBrace, &CsTokKind::RBrace)
    }

    fn find_matching_paren(&self, open: usize, limit: usize) -> usize {
        find_matching(self.tokens, open, limit, &CsTokKind::LParen, &CsTokKind::RParen)
    }

    fn find_matching_bracket(&self, open: usize, limit: usize) -> usize {
        find_matching(self.tokens, open, limit, &CsTokKind::LBracket, &CsTokKind::RBracket)
    }

    fn skip_balanced_angles(&self, open: usize, limit: usize) -> usize {
        skip_balanced_angles(self.tokens, open, limit)
    }

    fn ident_text_at(&self, idx: usize) -> Option<&'a str> {
        ident_text_at(self.tokens, idx)
    }

    fn kw_at(&self, idx: usize) -> Option<&'a str> {
        kw_at(self.tokens, idx)
    }

    fn is_kw(&self, idx: usize, kw: &str) -> bool {
        is_kw(self.tokens, idx, kw)
    }

    fn scan_tokens_for_refs(&mut self, start: usize, end: usize) {
        scan_tokens_for_refs(self.tokens, start, end, &mut self.imports);
    }

    fn read_qualified_name(&self, start: usize, limit: usize) -> Option<(String, usize)> {
        read_qualified_name(self.tokens, start, limit)
    }
}
