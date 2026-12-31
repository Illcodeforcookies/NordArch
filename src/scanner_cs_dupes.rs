use super::scanner_cs_lexer::{CsTokKind, CsToken};
use super::scanner_cs_refs::{
    advance_namespace_body, find_matching, find_stmt_end, ident_text_at, is_kw, kw_at,
    skip_attrs_check_test, skip_balanced_angles, skip_declaration_after_attrs,
};
use crate::schema::{
    build_function_fingerprint, coarse_type_code, format_fn_shape, FunctionFingerprint, LineIndex,
    NormToken,
};

pub(super) fn extract_cs_functions(source: &str, tokens: &[CsToken]) -> Vec<FunctionFingerprint> {
    let index = LineIndex::from_source(source);
    let mut ctx = CsDupeScanner {
        source,
        index: &index,
        tokens,
        pos: 0,
        out: Vec::new(),
    };
    ctx.parse_scope(tokens.len(), None);
    ctx.out.sort();
    ctx.out.dedup();
    ctx.out
}

struct CsDupeScanner<'a> {
    source: &'a str,
    index: &'a LineIndex<'a>,
    tokens: &'a [CsToken],
    pos: usize,
    out: Vec<FunctionFingerprint>,
}

impl<'a> CsDupeScanner<'a> {
    fn parse_scope(&mut self, limit: usize, owner: Option<&str>) {
        while self.pos < limit {
            let start_pos = self.pos;
            if matches!(self.tokens[self.pos].kind, CsTokKind::Semi) {
                self.pos += 1;
                continue;
            }
            if is_kw(self.tokens, self.pos, "namespace") {
                self.parse_namespace(limit);
                if self.pos <= start_pos {
                    self.pos = start_pos + 1;
                }
                continue;
            }
            if self.try_skip_test_attrs(limit) {
                skip_declaration_after_attrs(self.tokens, &mut self.pos, limit);
                if self.pos <= start_pos {
                    self.pos = start_pos + 1;
                }
                continue;
            }
            if self.pos >= limit {
                break;
            }
            if self.try_parse_type_or_method(limit, owner) {
                if self.pos <= start_pos {
                    self.pos = start_pos + 1;
                }
                continue;
            }
            self.pos = find_stmt_end(self.tokens, self.pos, limit);
            if self.pos <= start_pos {
                self.pos = start_pos + 1;
            }
        }
    }

    fn parse_namespace(&mut self, limit: usize) {
        if let Some(end) = advance_namespace_body(self.tokens, &mut self.pos, limit) {
            self.parse_scope(end, None);
            self.pos = (end + 1).min(limit);
        }
    }

    fn try_skip_test_attrs(&mut self, limit: usize) -> bool {
        skip_attrs_check_test(self.tokens, &mut self.pos, limit)
    }

    fn try_parse_type_or_method(&mut self, limit: usize, owner: Option<&str>) -> bool {
        let mut cur = self.pos;
        let mut is_public = false;
        while cur < limit {
            match kw_at(self.tokens, cur) {
                Some("public") => {
                    is_public = true;
                    cur += 1;
                }
                Some(
                    "private" | "internal" | "protected" | "static" | "partial" | "sealed"
                    | "abstract" | "readonly" | "ref" | "unsafe" | "new" | "file" | "virtual"
                    | "override" | "extern" | "async" | "required" | "volatile",
                ) => cur += 1,
                _ => break,
            }
        }
        if matches!(kw_at(self.tokens, cur), Some("class" | "struct" | "interface" | "record" | "enum")) {
            let is_enum = kw_at(self.tokens, cur) == Some("enum");
            cur += 1;
            if cur < limit && matches!(kw_at(self.tokens, cur), Some("class" | "struct")) {
                cur += 1;
            }
            let type_name = ident_text_at(self.tokens, cur).map(str::to_string);
            while cur < limit && !matches!(self.tokens[cur].kind, CsTokKind::LBrace | CsTokKind::Semi) {
                cur += 1;
            }
            if cur < limit && matches!(self.tokens[cur].kind, CsTokKind::LBrace) {
                let end = find_matching(self.tokens, cur, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
                self.pos = cur + 1;
                if !is_enum {
                    self.parse_scope(end, type_name.as_deref());
                }
                self.pos = (end + 1).min(limit);
            } else {
                self.pos = (cur + 1).min(limit);
            }
            return true;
        }
        let owner_name = match owner {
            Some(o) => o,
            None => return false,
        };
        let header_start = cur;
        let mut p = cur;
        let mut lparen_idx = None;
        while p < limit {
            match self.tokens[p].kind {
                CsTokKind::LParen => {
                    lparen_idx = Some(p);
                    break;
                }
                CsTokKind::Semi | CsTokKind::LBrace | CsTokKind::Eq | CsTokKind::EqArrow => {
                    break;
                }
                CsTokKind::Lt => {
                    let next = skip_balanced_angles(self.tokens, p, limit);
                    p = if next > p { next } else { p + 1 };
                }
                _ => p += 1,
            }
        }
        let Some(lp) = lparen_idx else {
            return false;
        };
        let rp = find_matching(self.tokens, lp, limit, &CsTokKind::LParen, &CsTokKind::RParen);
        let name_idx = lp.checked_sub(1).and_then(|mut idx| {
            if matches!(self.tokens.get(idx).map(|t| &t.kind), Some(CsTokKind::Gt)) {
                let mut depth = 1usize;
                while idx > header_start && depth > 0 {
                    idx -= 1;
                    match self.tokens[idx].kind {
                        CsTokKind::Gt => depth += 1,
                        CsTokKind::Lt => depth -= 1,
                        _ => {}
                    }
                }
                if depth != 0 {
                    return None;
                }
                idx = idx.checked_sub(1)?;
            }
            ident_text_at(self.tokens, idx).map(|_| idx)
        });
        let Some(ni) = name_idx else {
            return false;
        };
        let method_name = ident_text_at(self.tokens, ni).unwrap_or("").to_string();
        if method_name.is_empty() || method_name == owner_name {
            return false;
        }
        let mut after = rp + 1;
        while after < limit
            && !matches!(
                self.tokens[after].kind,
                CsTokKind::LBrace | CsTokKind::EqArrow | CsTokKind::Semi
            )
        {
            after += 1;
        }
        if after >= limit {
            return false;
        }
        let (body_start, body_end) = if matches!(self.tokens[after].kind, CsTokKind::LBrace) {
            let end = find_matching(self.tokens, after, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
            (after, end)
        } else if matches!(self.tokens[after].kind, CsTokKind::EqArrow) {
            let end = find_expr_body_end(self.tokens, after + 1, limit);
            (after + 1, end.saturating_sub(1))
        } else {
            self.pos = (after + 1).min(limit);
            return true;
        };
        if body_start > body_end {
            self.pos = limit;
            return true;
        }

        let line = self.index.line_of_byte(self.tokens[self.pos].start);
        let end_line = self
            .index
            .line_of_byte(self.tokens[body_end.min(self.tokens.len() - 1)].end);
        let ret_code = if ni > header_start {
            self.source
                .get(self.tokens[header_start].start..self.tokens[ni].start)
                .map(coarse_type_code)
                .unwrap_or('_')
        } else {
            '_'
        };
        let param_codes = parse_cs_param_codes(self.source, &self.tokens[lp + 1..rp]);
        let shape = format_fn_shape(&param_codes, ret_code);
        let (norm_toks, calls) = normalize_cs_body(&self.tokens[body_start..=body_end.min(self.tokens.len() - 1)]);
        if let Some(fp) = build_function_fingerprint(
            method_name,
            Some(owner_name.to_string()),
            line,
            end_line.max(line),
            is_public,
            param_codes.len().min(u8::MAX as usize) as u8,
            shape,
            &norm_toks,
            &calls,
        ) {
            self.out.push(fp);
        }
        self.pos = (body_end + 1).min(limit);
        true
    }
}

fn find_expr_body_end(tokens: &[CsToken], start: usize, limit: usize) -> usize {
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut i = start;
    while i < limit {
        match tokens[i].kind {
            CsTokKind::LBrace => brace_depth += 1,
            CsTokKind::RBrace => {
                if brace_depth == 0 {
                    return i;
                }
                brace_depth -= 1;
            }
            CsTokKind::LParen => paren_depth += 1,
            CsTokKind::RParen => paren_depth = paren_depth.saturating_sub(1),
            CsTokKind::LBracket => bracket_depth += 1,
            CsTokKind::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
            CsTokKind::Semi if brace_depth == 0 && paren_depth == 0 && bracket_depth == 0 => {
                return i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    limit
}

fn parse_cs_param_codes(source: &str, toks: &[CsToken]) -> Vec<char> {
    if toks.is_empty() {
        return Vec::new();
    }
    let mut codes = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, t) in toks.iter().enumerate() {
        match t.kind {
            CsTokKind::Lt | CsTokKind::LParen | CsTokKind::LBracket => depth += 1,
            CsTokKind::Gt | CsTokKind::RParen | CsTokKind::RBracket => depth = depth.saturating_sub(1),
            CsTokKind::Comma if depth == 0 => {
                if let Some(code) = cs_param_type_code(source, &toks[start..idx]) {
                    codes.push(code);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < toks.len() {
        if let Some(code) = cs_param_type_code(source, &toks[start..]) {
            codes.push(code);
        }
    }
    codes
}

fn cs_param_type_code(source: &str, param_toks: &[CsToken]) -> Option<char> {
    let mut i = 0usize;
    while i < param_toks.len() {
        if matches!(param_toks[i].kind, CsTokKind::LBracket) {
            i = find_matching(param_toks, i, param_toks.len(), &CsTokKind::LBracket, &CsTokKind::RBracket) + 1;
            continue;
        }
        if matches!(kw_at(param_toks, i), Some("ref" | "out" | "in" | "params" | "this" | "scoped" | "readonly")) {
            i += 1;
            continue;
        }
        break;
    }
    let first = param_toks.get(i)?;
    let last = param_toks.last()?;
    source.get(first.start..last.end).map(coarse_type_code)
}

fn normalize_cs_body(toks: &[CsToken]) -> (Vec<NormToken>, Vec<String>) {
    let mut out = Vec::with_capacity(toks.len());
    let mut calls = Vec::new();
    let mut idx = 0usize;
    while idx < toks.len() {
        let next_kind = toks.get(idx + 1).map(|t| &t.kind);
        match &toks[idx].kind {
            CsTokKind::LBrace => out.push(NormToken::BlockOpen),
            CsTokKind::RBrace => out.push(NormToken::BlockClose),
            CsTokKind::Comma => out.push(NormToken::Comma),
            CsTokKind::Eq => {
                if matches!(next_kind, Some(CsTokKind::Eq)) {
                    out.push(NormToken::BinEq);
                    idx += 1;
                } else {
                    out.push(NormToken::Assign);
                }
            }
            CsTokKind::EqArrow => out.push(NormToken::Lambda),
            CsTokKind::Dot => out.push(NormToken::Member),
            CsTokKind::LBracket => out.push(NormToken::Index),
            CsTokKind::StringLit | CsTokKind::CharLit => out.push(NormToken::LitStr),
            CsTokKind::NumberLit => out.push(NormToken::LitNum),
            CsTokKind::Lt | CsTokKind::Gt => {
                if matches!(next_kind, Some(CsTokKind::Eq)) {
                    idx += 1;
                }
                out.push(NormToken::BinOrd);
            }
            CsTokKind::OtherPunct('!') => {
                if matches!(next_kind, Some(CsTokKind::Eq)) {
                    out.push(NormToken::BinNe);
                    idx += 1;
                } else {
                    out.push(NormToken::UnOp);
                }
            }
            CsTokKind::OtherPunct('&') => {
                if matches!(next_kind, Some(CsTokKind::OtherPunct('&'))) {
                    out.push(NormToken::BinLogic);
                    idx += 1;
                } else {
                    out.push(NormToken::BinBit);
                }
            }
            CsTokKind::OtherPunct('|') => {
                if matches!(next_kind, Some(CsTokKind::OtherPunct('|'))) {
                    out.push(NormToken::BinLogic);
                    idx += 1;
                } else {
                    out.push(NormToken::BinBit);
                }
            }
            CsTokKind::OtherPunct('+') => out.push(NormToken::BinAdd),
            CsTokKind::OtherPunct('-') => out.push(NormToken::BinSub),
            CsTokKind::OtherPunct('*') => out.push(NormToken::BinMul),
            CsTokKind::OtherPunct('/') => out.push(NormToken::BinDiv),
            CsTokKind::OtherPunct('%') => out.push(NormToken::BinMod),
            CsTokKind::OtherPunct('?') => out.push(NormToken::Question),
            CsTokKind::Ident { text, verbatim } => {
                if !verbatim {
                    match text.as_str() {
                        "if" => { out.push(NormToken::If); idx += 1; continue; }
                        "else" => { out.push(NormToken::Else); idx += 1; continue; }
                        "for" | "foreach" => { out.push(NormToken::For); idx += 1; continue; }
                        "while" | "do" => { out.push(NormToken::While); idx += 1; continue; }
                        "switch" => { out.push(NormToken::Match); idx += 1; continue; }
                        "case" => { out.push(NormToken::Case); idx += 1; continue; }
                        "return" => { out.push(NormToken::Return); idx += 1; continue; }
                        "break" => { out.push(NormToken::Break); idx += 1; continue; }
                        "continue" => { out.push(NormToken::Continue); idx += 1; continue; }
                        "try" => { out.push(NormToken::Try); idx += 1; continue; }
                        "catch" => { out.push(NormToken::Catch); idx += 1; continue; }
                        "throw" => { out.push(NormToken::Throw); idx += 1; continue; }
                        "await" => { out.push(NormToken::Await); idx += 1; continue; }
                        "yield" => { out.push(NormToken::Yield); idx += 1; continue; }
                        "var" | "let" | "int" | "long" | "double" | "decimal" | "float"
                        | "string" | "bool" => { out.push(NormToken::Let); idx += 1; continue; }
                        "true" | "false" => { out.push(NormToken::LitBool); idx += 1; continue; }
                        "null" => { out.push(NormToken::LitNull); idx += 1; continue; }
                        "and" | "or" => { out.push(NormToken::BinLogic); idx += 1; continue; }
                        "not" => { out.push(NormToken::UnOp); idx += 1; continue; }
                        "new" => { out.push(NormToken::StructLit); idx += 1; continue; }
                        _ => {}
                    }
                }
                let mut call_after = idx + 1;
                if matches!(toks.get(call_after).map(|t| &t.kind), Some(CsTokKind::Lt)) {
                    call_after = skip_balanced_angles(toks, call_after, toks.len());
                }
                if matches!(toks.get(call_after).map(|t| &t.kind), Some(CsTokKind::LParen)) {
                    calls.push(text.clone());
                    out.push(NormToken::Call);
                } else {
                    out.push(NormToken::Ident);
                }
            }
            _ => {}
        }
        idx += 1;
    }
    (out, calls)
}
