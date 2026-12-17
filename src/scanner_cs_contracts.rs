use super::scanner_cs_lexer::{CsTokKind, CsToken};
use super::scanner_cs_refs::{
    find_matching, find_stmt_end, ident_text_at, is_kw, kw_at, read_qualified_name,
    skip_balanced_angles, skip_declaration_after_attrs, TEST_ATTRS,
};
use crate::schema::{
    extract_preceding_comment, normalize_signature, sort_contracts, CommentStyle, ContractItem,
    ContractKind, ContractMember, LineIndex,
};

const MODIFIERS: &[&str] = &[
    "public", "private", "internal", "protected", "static", "partial", "sealed", "abstract",
    "readonly", "ref", "unsafe", "new", "file", "virtual", "override", "extern", "async",
    "required", "volatile",
];

pub(super) fn extract_cs_contracts(source: &str, tokens: &[CsToken]) -> Vec<ContractItem> {
    let index = LineIndex::from_source(source);
    let mut ctx = CsContractExtractor {
        index: &index,
        tokens,
        pos: 0,
        items: Vec::new(),
    };
    ctx.parse_scope(tokens.len());
    sort_contracts(&mut ctx.items);
    ctx.items
}

struct CsContractExtractor<'a> {
    index: &'a LineIndex<'a>,
    tokens: &'a [CsToken],
    pos: usize,
    items: Vec<ContractItem>,
}

impl<'a> CsContractExtractor<'a> {
    fn parse_scope(&mut self, limit: usize) {
        while self.pos < limit {
            let kind = &self.tokens[self.pos].kind;
            if matches!(kind, CsTokKind::Semi) {
                self.pos += 1;
                continue;
            }
            if self.try_skip_using(limit) {
                continue;
            }
            if is_kw(self.tokens, self.pos, "namespace") {
                self.parse_namespace(limit);
                continue;
            }
            if self.try_skip_attrs_check_test(limit) {
                skip_declaration_after_attrs(self.tokens, &mut self.pos, limit);
                continue;
            }
            if self.try_parse_type(limit) {
                continue;
            }
            self.pos = find_stmt_end(self.tokens, self.pos, limit);
        }
    }

    fn try_skip_using(&mut self, limit: usize) -> bool {
        let mut cur = self.pos;
        if is_kw(self.tokens, cur, "global") {
            cur += 1;
        }
        if !is_kw(self.tokens, cur, "using") {
            return false;
        }
        cur += 1;
        if cur >= limit
            || matches!(self.tokens[cur].kind, CsTokKind::LParen)
            || is_kw(self.tokens, cur, "var")
        {
            return false;
        }
        while cur < limit && !matches!(self.tokens[cur].kind, CsTokKind::Semi) {
            cur += 1;
        }
        self.pos = (cur + 1).min(limit);
        true
    }

    fn parse_namespace(&mut self, limit: usize) {
        self.pos += 1;
        while self.pos < limit
            && !matches!(
                self.tokens[self.pos].kind,
                CsTokKind::Semi | CsTokKind::LBrace
            )
        {
            self.pos += 1;
        }
        if self.pos < limit && matches!(self.tokens[self.pos].kind, CsTokKind::Semi) {
            self.pos += 1;
        } else if self.pos < limit && matches!(self.tokens[self.pos].kind, CsTokKind::LBrace) {
            let end = find_matching(self.tokens, self.pos, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
            self.pos += 1;
            self.parse_scope(end);
            self.pos = (end + 1).min(limit);
        }
    }

    fn try_skip_attrs_check_test(&mut self, limit: usize) -> bool {
        let mut is_test = false;
        while self.pos < limit && matches!(self.tokens[self.pos].kind, CsTokKind::LBracket) {
            let end_br = find_matching(self.tokens, self.pos, limit, &CsTokKind::LBracket, &CsTokKind::RBracket);
            let mut inner = self.pos + 1;
            while inner < end_br {
                if let Some((qname, after)) = read_qualified_name(self.tokens, inner, end_br) {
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
            self.pos = (end_br + 1).min(limit);
        }
        is_test
    }

    fn try_parse_type(&mut self, limit: usize) -> bool {
        let decl_start = self.pos;
        let mut cur = self.pos;
        let mut is_public = false;

        while cur < limit {
            if let Some(kw) = kw_at(self.tokens, cur) {
                if kw == "public" {
                    is_public = true;
                }
                if MODIFIERS.contains(&kw) {
                    cur += 1;
                    continue;
                }
            }
            break;
        }

        let Some(kind_kw) = kw_at(self.tokens, cur) else {
            return false;
        };
        if !matches!(
            kind_kw,
            "class" | "struct" | "interface" | "enum" | "record" | "delegate"
        ) {
            return false;
        }

        let mut name_pos = cur + 1;
        if kind_kw == "record" && matches!(kw_at(self.tokens, name_pos), Some("class" | "struct")) {
            name_pos += 1;
        }

        if kind_kw == "delegate" {
            let end_stmt = find_stmt_end(self.tokens, cur + 1, limit);
            if is_public {
                let name = find_delegate_name(self.tokens, cur + 1, end_stmt);
                if let Some(name) = name {
                    let start_byte = self.tokens[decl_start].start;
                    let end_byte = self.tokens[end_stmt.saturating_sub(1)].end;
                    let line = self.index.line_of_byte(start_byte);
                    let sig = normalize_signature(self.index.slice_bytes(start_byte, end_byte).unwrap_or(&name), 160);
                    let doc = extract_preceding_comment(self.index, line, CommentStyle::Slash);
                    self.items.push(ContractItem {
                        name,
                        kind: ContractKind::Type,
                        line,
                        signature: sig,
                        doc,
                        members: Vec::new(),
                    });
                }
            }
            self.pos = end_stmt;
            return true;
        }

        let Some(type_name) = ident_text_at(self.tokens, name_pos).map(str::to_string) else {
            return false;
        };

        let mut p = name_pos + 1;
        if p < limit && matches!(self.tokens[p].kind, CsTokKind::Lt) {
            p = skip_balanced_angles(self.tokens, p, limit);
        }
        while p < limit && !matches!(self.tokens[p].kind, CsTokKind::LBrace | CsTokKind::Semi) {
            p += 1;
        }

        let start_byte = self.tokens[decl_start].start;
        let line = self.index.line_of_byte(start_byte);
        let sig_end_byte = if p < limit {
            self.tokens[p].start
        } else {
            self.tokens[limit.saturating_sub(1)].end
        };
        let sig = normalize_signature(
            self.index.slice_bytes(start_byte, sig_end_byte).unwrap_or(&type_name),
            160,
        );
        let doc = extract_preceding_comment(self.index, line, CommentStyle::Slash);

        let kind = match kind_kw {
            "class" => ContractKind::Class,
            "struct" => ContractKind::Struct,
            "interface" => ContractKind::Interface,
            "enum" => ContractKind::Enum,
            "record" => ContractKind::Record,
            _ => ContractKind::Type,
        };

        let mut members = Vec::new();
        if p < limit && matches!(self.tokens[p].kind, CsTokKind::LBrace) {
            let body_end = find_matching(self.tokens, p, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
            if is_public {
                if kind == ContractKind::Enum {
                    members = self.parse_enum_members(p + 1, body_end);
                } else {
                    members = self.parse_type_members(p + 1, body_end, kind == ContractKind::Interface);
                }
            }
            self.pos = (body_end + 1).min(limit);
        } else if p < limit && matches!(self.tokens[p].kind, CsTokKind::Semi) {
            self.pos = p + 1;
        } else {
            self.pos = limit;
        }

        if is_public {
            self.items.push(ContractItem {
                name: type_name,
                kind,
                line,
                signature: sig,
                doc,
                members,
            });
        }
        true
    }

    fn parse_enum_members(&self, start: usize, limit: usize) -> Vec<ContractMember> {
        let mut out = Vec::new();
        let mut p = start;
        while p < limit {
            if matches!(self.tokens[p].kind, CsTokKind::LBracket) {
                p = (find_matching(self.tokens, p, limit, &CsTokKind::LBracket, &CsTokKind::RBracket) + 1).min(limit);
                continue;
            }
            if let Some(name) = ident_text_at(self.tokens, p) {
                let line = self.index.line_of_byte(self.tokens[p].start);
                out.push(ContractMember {
                    name: name.to_string(),
                    kind: ContractKind::Const,
                    line,
                    signature: name.to_string(),
                    doc: extract_preceding_comment(self.index, line, CommentStyle::Slash),
                });
                while p < limit && !matches!(self.tokens[p].kind, CsTokKind::Comma) {
                    p += 1;
                }
            }
            p += 1;
        }
        out
    }

    fn parse_type_members(
        &mut self,
        start: usize,
        limit: usize,
        is_interface: bool,
    ) -> Vec<ContractMember> {
        let mut members = Vec::new();
        let saved_pos = self.pos;
        self.pos = start;

        while self.pos < limit {
            if matches!(self.tokens[self.pos].kind, CsTokKind::Semi) {
                self.pos += 1;
                continue;
            }
            if self.try_skip_attrs_check_test(limit) {
                skip_declaration_after_attrs(self.tokens, &mut self.pos, limit);
                continue;
            }

            let member_start = self.pos;
            let mut cur = self.pos;
            let mut has_public = false;
            let mut has_private_or_internal = false;
            let mut is_const = false;

            while cur < limit {
                if let Some(kw) = kw_at(self.tokens, cur) {
                    if kw == "public" {
                        has_public = true;
                    } else if matches!(kw, "private" | "internal" | "protected") {
                        has_private_or_internal = true;
                    } else if kw == "const" {
                        is_const = true;
                        cur += 1;
                        continue;
                    }
                    if MODIFIERS.contains(&kw) {
                        cur += 1;
                        continue;
                    }
                }
                break;
            }

            if matches!(
                kw_at(self.tokens, cur),
                Some("class" | "struct" | "interface" | "enum" | "record" | "delegate")
            ) {
                self.pos = member_start;
                if self.try_parse_type(limit) {
                    continue;
                }
            }

            let is_member_public = has_public || (is_interface && !has_private_or_internal);
            let (header_end, next_pos) = scan_member_extent(self.tokens, cur, limit);
            if is_member_public {
                if let Some(member) =
                    build_cs_member(self.index, self.tokens, member_start, header_end, is_const)
                {
                    members.push(member);
                }
            }
            self.pos = next_pos.max(self.pos + 1).min(limit);
        }

        self.pos = saved_pos;
        members
    }
}

fn find_delegate_name(tokens: &[CsToken], start: usize, limit: usize) -> Option<String> {
    let mut i = start;
    let mut last_ident: Option<String> = None;
    while i < limit
        && !matches!(
            tokens[i].kind,
            CsTokKind::LParen | CsTokKind::Lt | CsTokKind::Semi
        )
    {
        if let Some(id) = ident_text_at(tokens, i) {
            last_ident = Some(id.to_string());
        }
        i += 1;
    }
    last_ident
}

fn scan_member_extent(tokens: &[CsToken], start: usize, limit: usize) -> (usize, usize) {
    let mut p = start;
    while p < limit {
        match tokens[p].kind {
            CsTokKind::LBrace => {
                let end = find_matching(tokens, p, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
                let mut next = (end + 1).min(limit);
                if next < limit && matches!(tokens[next].kind, CsTokKind::Eq) {
                    next = find_stmt_end(tokens, next, limit);
                }
                return (p, next);
            }
            CsTokKind::EqArrow => {
                let next = find_stmt_end(tokens, p, limit);
                return (p, next);
            }
            CsTokKind::Semi => return (p, p + 1),
            CsTokKind::LParen => p = (find_matching(tokens, p, limit, &CsTokKind::LParen, &CsTokKind::RParen) + 1).min(limit),
            CsTokKind::LBracket => p = (find_matching(tokens, p, limit, &CsTokKind::LBracket, &CsTokKind::RBracket) + 1).min(limit),
            _ => p += 1,
        }
    }
    (limit, limit)
}

fn build_cs_member(
    index: &LineIndex<'_>,
    tokens: &[CsToken],
    start: usize,
    header_end: usize,
    is_const: bool,
) -> Option<ContractMember> {
    if start >= header_end || header_end > tokens.len() {
        return None;
    }
    let mut has_paren = false;
    let mut has_eq = false;
    let mut last_ident: Option<String> = None;
    let mut i = start;
    while i < header_end {
        match tokens[i].kind {
            CsTokKind::LParen => {
                if !has_eq {
                    has_paren = true;
                }
                break;
            }
            CsTokKind::Lt => {
                i = skip_balanced_angles(tokens, i, header_end);
                continue;
            }
            CsTokKind::Eq => {
                has_eq = true;
                break;
            }
            _ => {
                if let Some(id) = ident_text_at(tokens, i) {
                    last_ident = Some(id.to_string());
                }
            }
        }
        i += 1;
    }
    let name = last_ident?;
    let is_property_brace = !has_paren && !has_eq && matches!(tokens.get(header_end).map(|t| &t.kind), Some(CsTokKind::LBrace));
    let is_property_arrow = !has_paren && !has_eq && matches!(tokens.get(header_end).map(|t| &t.kind), Some(CsTokKind::EqArrow));
    let kind = if is_const {
        ContractKind::Const
    } else if has_paren {
        ContractKind::Method
    } else if is_property_brace || is_property_arrow {
        ContractKind::Property
    } else {
        ContractKind::Field
    };
    let start_byte = tokens[start].start;
    let end_byte = tokens[header_end.saturating_sub(1)].end;
    let line = index.line_of_byte(start_byte);
    let sig = normalize_signature(index.slice_bytes(start_byte, end_byte).unwrap_or(&name), 160);
    let doc = extract_preceding_comment(index, line, CommentStyle::Slash);
    Some(ContractMember {
        name,
        kind,
        line,
        signature: sig,
        doc,
    })
}
