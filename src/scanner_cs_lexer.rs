use crate::schema::ScanError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CsTokKind {
    Ident { text: String, verbatim: bool },
    StringLit, CharLit, NumberLit,
    LBrace, RBrace, LParen, RParen, LBracket, RBracket,
    Semi, Dot, ColonColon, Colon, Comma, Eq, EqArrow, Lt, Gt,
    OtherPunct(char),
}

#[derive(Debug, Clone)]
pub(super) struct CsToken {
    pub(super) kind: CsTokKind,
    pub(super) start: usize,
    pub(super) end: usize,
}

#[derive(Debug, Clone)]
enum DirKind { If(String), Elif(String), Else, Endif, Other }

#[derive(Debug, Clone)]
enum RawItem { Tok(CsToken), Dir(DirKind) }

pub(super) fn lex_csharp(path: &str, src: &str) -> Result<Vec<CsToken>, ScanError> {
    let mut lexer = Lexer::new(path, src);
    let raw = lexer.lex_all()?;
    let mut idx = 0usize;
    let tokens = resolve_directives(&raw, &mut idx, false);
    verify_delimiters(path, &tokens)?;
    Ok(tokens)
}

struct Lexer<'a> {
    path: &'a str,
    bytes: &'a [u8],
    src: &'a str,
    pos: usize,
    at_line_start: bool,
}

impl<'a> Lexer<'a> {
    fn new(path: &'a str, src: &'a str) -> Self {
        Self {
            path,
            bytes: src.as_bytes(),
            src,
            pos: 0,
            at_line_start: true,
        }
    }

    fn err(&self, msg: &str) -> ScanError {
        ScanError::new(self.path, msg)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn lex_all(&mut self) -> Result<Vec<RawItem>, ScanError> {
        let mut out = Vec::new();
        while self.pos < self.bytes.len() {
            self.lex_next_item(&mut out)?;
        }
        Ok(out)
    }

    fn lex_next_item(&mut self, out: &mut Vec<RawItem>) -> Result<(), ScanError> {
        let Some(b) = self.peek() else {
            return Ok(());
        };
        if b == b'\n' {
            self.pos += 1;
            self.at_line_start = true;
            return Ok(());
        }
        if b == b' ' || b == b'\t' || b == b'\r' {
            self.pos += 1;
            return Ok(());
        }
        if b == b'/' && self.peek_at(1) == Some(b'/') {
            self.skip_line_comment();
            return Ok(());
        }
        if b == b'/' && self.peek_at(1) == Some(b'*') {
            self.skip_block_comment()?;
            return Ok(());
        }
        if b == b'#' && self.at_line_start {
            let dir = self.read_directive();
            out.push(RawItem::Dir(dir));
            return Ok(());
        }
        self.at_line_start = false;
        let tok_start = self.pos;

        if b == b'$' && self.try_lex_interpolated_string(tok_start, out)? {
            return Ok(());
        }
        if b == b'@' && self.peek_at(1) == Some(b'$') && self.peek_at(2) == Some(b'"') {
            self.pos += 2;
            return self.lex_interpolated_quoted(1, true, tok_start, out);
        }
        if b == b'@' && self.peek_at(1) == Some(b'"') {
            self.pos += 2;
            self.skip_verbatim_string()?;
            out.push(tok_item(CsTokKind::StringLit, tok_start, self.pos));
            return Ok(());
        }
        if b == b'"' {
            self.lex_plain_or_raw_string()?;
            out.push(tok_item(CsTokKind::StringLit, tok_start, self.pos));
            return Ok(());
        }
        if b == b'\'' {
            self.skip_char_literal()?;
            out.push(tok_item(CsTokKind::CharLit, tok_start, self.pos));
            return Ok(());
        }
        if b == b'@' && self.peek_at(1).is_some_and(is_ident_start_byte) {
            self.pos += 1;
            let text = self.read_ident();
            out.push(tok_item(CsTokKind::Ident { text, verbatim: true }, tok_start, self.pos));
            return Ok(());
        }
        if is_ident_start_byte(b) {
            let text = self.read_ident();
            out.push(tok_item(CsTokKind::Ident { text, verbatim: false }, tok_start, self.pos));
            return Ok(());
        }
        if b.is_ascii_digit() {
            self.skip_number();
            out.push(tok_item(CsTokKind::NumberLit, tok_start, self.pos));
            return Ok(());
        }

        let kind = self.lex_punct();
        out.push(tok_item(kind, tok_start, self.pos));
        Ok(())
    }

    fn skip_line_comment(&mut self) {
        self.pos += 2;
        while let Some(b) = self.peek() {
            if b == b'\n' {
                break;
            }
            self.pos += 1;
        }
    }

    fn skip_block_comment(&mut self) -> Result<(), ScanError> {
        self.pos += 2;
        while self.pos + 1 < self.bytes.len() {
            if self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/' {
                self.pos += 2;
                return Ok(());
            }
            self.pos += 1;
        }
        Err(self.err("Oavslutad blockkommentar /* i C#-fil."))
    }

    fn read_directive(&mut self) -> DirKind {
        self.pos += 1;
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b'\n' {
                break;
            }
            self.pos += 1;
        }
        self.at_line_start = false;
        let raw_line = self.src[start..self.pos].trim();
        let line = raw_line.split("//").next().unwrap_or(raw_line).trim();
        if let Some(rest) = strip_dir_kw(line, "if") {
            DirKind::If(rest.to_string())
        } else if let Some(rest) = strip_dir_kw(line, "elif") {
            DirKind::Elif(rest.to_string())
        } else if strip_dir_kw(line, "else").is_some() {
            DirKind::Else
        } else if strip_dir_kw(line, "endif").is_some() {
            DirKind::Endif
        } else {
            DirKind::Other
        }
    }

    fn try_lex_interpolated_string(
        &mut self,
        tok_start: usize,
        out: &mut Vec<RawItem>,
    ) -> Result<bool, ScanError> {
        let mut dollars = 0usize;
        while self.peek_at(dollars) == Some(b'$') {
            dollars += 1;
        }
        let mut cursor = dollars;
        let mut verbatim = false;
        if dollars == 1 && self.peek_at(cursor) == Some(b'@') {
            verbatim = true;
            cursor += 1;
        }
        if self.peek_at(cursor) != Some(b'"') {
            return Ok(false);
        }
        self.pos += cursor;
        self.lex_interpolated_quoted(dollars, verbatim, tok_start, out)?;
        Ok(true)
    }

    fn lex_interpolated_quoted(
        &mut self,
        dollars: usize,
        verbatim: bool,
        tok_start: usize,
        out: &mut Vec<RawItem>,
    ) -> Result<(), ScanError> {
        let quote_count = self.count_run(b'"');
        if quote_count >= 3 && !verbatim {
            self.pos += quote_count;
            self.lex_interp_raw_body(dollars, quote_count, out)?;
        } else {
            self.pos += 1;
            self.lex_interp_std_body(verbatim, out)?;
        }
        out.push(tok_item(CsTokKind::StringLit, tok_start, self.pos));
        Ok(())
    }

    fn lex_interp_std_body(&mut self, verbatim: bool, out: &mut Vec<RawItem>) -> Result<(), ScanError> {
        while let Some(b) = self.peek() {
            if verbatim {
                if b == b'"' {
                    if self.peek_at(1) == Some(b'"') {
                        self.pos += 2;
                        continue;
                    }
                    self.pos += 1;
                    return Ok(());
                }
            } else {
                if b == b'\\' {
                    self.pos += if self.peek_at(1).is_some() { 2 } else { 1 };
                    continue;
                }
                if b == b'\n' || b == b'\r' {
                    return Err(self.err("Oavslutad interpolerad sträng i C#-fil."));
                }
                if b == b'"' {
                    self.pos += 1;
                    return Ok(());
                }
            }
            if b == b'{' {
                if self.peek_at(1) == Some(b'{') {
                    self.pos += 2;
                    continue;
                }
                self.pos += 1;
                self.lex_interp_expr(1, out)?;
                continue;
            }
            if b == b'}' && self.peek_at(1) == Some(b'}') {
                self.pos += 2;
                continue;
            }
            self.pos += 1;
        }
        Err(self.err("Oavslutad interpolerad sträng i C#-fil."))
    }

    fn lex_interp_raw_body(
        &mut self,
        dollars: usize,
        quote_count: usize,
        out: &mut Vec<RawItem>,
    ) -> Result<(), ScanError> {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                let run = self.count_run(b'"');
                if run >= quote_count {
                    self.pos += quote_count;
                    return Ok(());
                }
                self.pos += run;
                continue;
            }
            if b == b'{' {
                let run = self.count_run(b'{');
                if run >= dollars {
                    self.pos += run;
                    self.lex_interp_expr(dollars, out)?;
                    continue;
                }
                self.pos += run;
                continue;
            }
            self.pos += 1;
        }
        Err(self.err("Oavslutad interpolerad råsträng i C#-fil."))
    }

    fn lex_interp_expr(&mut self, close_braces: usize, out: &mut Vec<RawItem>) -> Result<(), ScanError> {
        let mut depth = 0usize;
        while self.pos < self.bytes.len() {
            let b = self.peek().unwrap();
            if b == b'}' && depth == 0 {
                let run = self.count_run(b'}');
                if run >= close_braces {
                    self.pos += close_braces;
                    return Ok(());
                }
            }
            let before = out.len();
            self.lex_next_item(out)?;
            for item in &out[before..] {
                if let RawItem::Tok(tok) = item {
                    match tok.kind {
                        CsTokKind::LBrace => depth += 1,
                        CsTokKind::RBrace => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
            }
        }
        Err(self.err("Oavslutat interpolationsuttryck { } i C#-sträng."))
    }

    fn lex_plain_or_raw_string(&mut self) -> Result<(), ScanError> {
        let quote_count = self.count_run(b'"');
        if quote_count >= 3 {
            self.pos += quote_count;
            while self.pos < self.bytes.len() {
                if self.bytes[self.pos] == b'"' {
                    let run = self.count_run(b'"');
                    self.pos += if run >= quote_count { quote_count } else { run };
                    if run >= quote_count {
                        return Ok(());
                    }
                } else {
                    self.pos += 1;
                }
            }
            return Err(self.err("Oavslutad C#-råsträng \"\"\"...\"\"\"."));
        }
        self.skip_quoted_literal(b'"', "Oavslutad strängliteral i C#-fil.")
    }

    fn skip_char_literal(&mut self) -> Result<(), ScanError> {
        self.skip_quoted_literal(b'\'', "Oavslutad teckenliteral i C#-fil.")
    }

    fn skip_quoted_literal(&mut self, delim: u8, err_msg: &str) -> Result<(), ScanError> {
        self.pos += 1;
        while let Some(b) = self.peek() {
            if b == b'\\' {
                self.pos += if self.peek_at(1).is_some() { 2 } else { 1 };
            } else if b == delim {
                self.pos += 1;
                return Ok(());
            } else if b == b'\n' || b == b'\r' {
                return Err(self.err(err_msg));
            } else {
                self.pos += 1;
            }
        }
        Err(self.err(err_msg))
    }

    fn skip_verbatim_string(&mut self) -> Result<(), ScanError> {
        while let Some(b) = self.peek() {
            if b == b'"' {
                if self.peek_at(1) == Some(b'"') {
                    self.pos += 2;
                    continue;
                }
                self.pos += 1;
                return Ok(());
            }
            self.pos += 1;
        }
        Err(self.err("Oavslutad verbatim-sträng @\"...\" i C#-fil."))
    }

    fn count_run(&self, ch: u8) -> usize {
        let mut n = 0usize;
        while self.peek_at(n) == Some(ch) {
            n += 1;
        }
        n
    }

    fn read_ident(&mut self) -> String {
        let start = self.pos;
        if let Some(ch) = self.src[self.pos..].chars().next() {
            self.pos += ch.len_utf8();
        }
        while let Some(ch) = self.src[self.pos..].chars().next() {
            if is_ident_continue_char(ch) {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn skip_number(&mut self) {
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric()
                || b == b'_'
                || (b == b'.' && self.peek_at(1).is_some_and(|n| n.is_ascii_digit()))
            {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn lex_punct(&mut self) -> CsTokKind {
        let b = self.bytes[self.pos];
        if b == b':' && self.peek_at(1) == Some(b':') {
            self.pos += 2;
            return CsTokKind::ColonColon;
        }
        if b == b'=' && self.peek_at(1) == Some(b'>') {
            self.pos += 2;
            return CsTokKind::EqArrow;
        }
        if let Some(ch) = self.src[self.pos..].chars().next() {
            self.pos += ch.len_utf8();
            return match ch {
                '{' => CsTokKind::LBrace, '}' => CsTokKind::RBrace,
                '(' => CsTokKind::LParen, ')' => CsTokKind::RParen,
                '[' => CsTokKind::LBracket, ']' => CsTokKind::RBracket,
                ';' => CsTokKind::Semi, '.' => CsTokKind::Dot,
                ':' => CsTokKind::Colon, ',' => CsTokKind::Comma,
                '=' => CsTokKind::Eq, '<' => CsTokKind::Lt,
                '>' => CsTokKind::Gt, other => CsTokKind::OtherPunct(other),
            };
        }
        self.pos += 1;
        CsTokKind::OtherPunct('?')
    }
}

fn strip_dir_kw<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(kw)?;
    (rest.is_empty() || rest.chars().next().is_some_and(|c| c.is_whitespace()))
        .then(|| rest.trim())
}

fn resolve_directives(raw: &[RawItem], idx: &mut usize, stop_on_branch: bool) -> Vec<CsToken> {
    let mut out = Vec::new();
    while *idx < raw.len() {
        match &raw[*idx] {
            RawItem::Tok(t) => { out.push(t.clone()); *idx += 1; }
            RawItem::Dir(DirKind::Other) => *idx += 1,
            RawItem::Dir(DirKind::Elif(_)) | RawItem::Dir(DirKind::Else) | RawItem::Dir(DirKind::Endif) => {
                if stop_on_branch { break; }
                *idx += 1;
            }
            RawItem::Dir(DirKind::If(cond)) => {
                let mut branches: Vec<(bool, Vec<CsToken>)> = Vec::new();
                let mut cur_enabled = !is_false_cond(cond);
                *idx += 1;
                loop {
                    let toks = resolve_directives(raw, idx, true);
                    branches.push((cur_enabled, toks));
                    match raw.get(*idx) {
                        Some(RawItem::Dir(DirKind::Elif(next_cond))) => {
                            cur_enabled = !is_false_cond(next_cond);
                            *idx += 1;
                        }
                        Some(RawItem::Dir(DirKind::Else)) => { cur_enabled = true; *idx += 1; }
                        Some(RawItem::Dir(DirKind::Endif)) => { *idx += 1; break; }
                        _ => break,
                    }
                }
                let active: Vec<&Vec<CsToken>> =
                    branches.iter().filter(|(en, _)| *en).map(|(_, toks)| toks).collect();
                if active.iter().all(|toks| braces_balanced(toks)) {
                    for toks in active { out.extend(toks.iter().cloned()); }
                } else if let Some(first) = active.first() {
                    out.extend(first.iter().cloned());
                }
            }
        }
    }
    out
}

fn is_false_cond(cond: &str) -> bool { matches!(cond.trim(), "false" | "0") }

fn braces_balanced(tokens: &[CsToken]) -> bool {
    let mut depth = 0isize;
    for t in tokens {
        match t.kind {
            CsTokKind::LBrace => depth += 1,
            CsTokKind::RBrace => { depth -= 1; if depth < 0 { return false; } }
            _ => {}
        }
    }
    depth == 0
}

fn tok_item(kind: CsTokKind, start: usize, end: usize) -> RawItem {
    RawItem::Tok(CsToken { kind, start, end })
}

fn verify_delimiters(path: &str, tokens: &[CsToken]) -> Result<(), ScanError> {
    let mut stack: Vec<char> = Vec::new();
    for t in tokens {
        match t.kind {
            CsTokKind::LBrace => stack.push('{'),
            CsTokKind::LParen => stack.push('('),
            CsTokKind::LBracket => stack.push('['),
            CsTokKind::RBrace if stack.pop() != Some('{') => return Err(ScanError::new(path, "Obalanserad '}' i C#-fil.")),
            CsTokKind::RParen if stack.pop() != Some('(') => return Err(ScanError::new(path, "Obalanserad ')' i C#-fil.")),
            CsTokKind::RBracket if stack.pop() != Some('[') => return Err(ScanError::new(path, "Obalanserad ']' i C#-fil.")),
            _ => {}
        }
    }
    if let Some(open) = stack.pop() {
        return Err(ScanError::new(path, format!("Oavslutad '{open}' i C#-fil.")));
    }
    Ok(())
}

fn is_ident_start_byte(b: u8) -> bool { b.is_ascii_alphabetic() || b == b'_' || b >= 0x80 }
fn is_ident_continue_char(ch: char) -> bool { ch.is_alphanumeric() || ch == '_' }
