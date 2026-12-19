use crate::schema::ScanError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SqlTokKind {
    Ident { text: String, quoted: bool },
    StringLit,
    NumberLit,
    LParen,
    RParen,
    Comma,
    Semi,
    Dot,
    Other(char),
}

#[derive(Debug, Clone)]
pub(super) struct SqlToken {
    pub(super) kind: SqlTokKind,
    pub(super) start: usize,
    pub(super) end: usize,
}

pub(super) fn lex_sql(path: &str, src: &str, tolerant: bool) -> Result<Vec<SqlToken>, ScanError> {
    let mut lexer = SqlLexer {
        path,
        src,
        bytes: src.as_bytes(),
        pos: 0,
        tolerant,
    };
    lexer.lex_all()
}

struct SqlLexer<'a> {
    path: &'a str,
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    tolerant: bool,
}

impl<'a> SqlLexer<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn lex_all(&mut self) -> Result<Vec<SqlToken>, ScanError> {
        let mut out = Vec::new();
        while let Some(b) = self.peek() {
            if b.is_ascii_whitespace() {
                self.pos += 1;
                continue;
            }
            if b == b'-' && self.peek_at(1) == Some(b'-') {
                while let Some(c) = self.peek() {
                    self.pos += 1;
                    if c == b'\n' {
                        break;
                    }
                }
                continue;
            }
            if b == b'/' && self.peek_at(1) == Some(b'*') {
                self.skip_block_comment()?;
                continue;
            }
            let start = self.pos;
            if (b == b'e' || b == b'E') && self.peek_at(1) == Some(b'\'') {
                self.pos += 2;
                self.skip_single_quote(true)?;
                out.push(SqlToken { kind: SqlTokKind::StringLit, start, end: self.pos });
                continue;
            }
            if b == b'\'' {
                self.pos += 1;
                self.skip_single_quote(false)?;
                out.push(SqlToken { kind: SqlTokKind::StringLit, start, end: self.pos });
                continue;
            }
            if b == b'$' {
                if let Some(tag_len) = self.dollar_tag_len() {
                    self.pos += tag_len;
                    self.skip_dollar_quote(tag_len)?;
                    out.push(SqlToken { kind: SqlTokKind::StringLit, start, end: self.pos });
                    continue;
                }
            }
            if matches!(b, b'"' | b'`') {
                let text = self.read_quoted_ident(b)?;
                out.push(SqlToken { kind: SqlTokKind::Ident { text, quoted: true }, start, end: self.pos });
                continue;
            }
            if b == b'[' {
                let text = self.read_bracket_ident()?;
                out.push(SqlToken { kind: SqlTokKind::Ident { text, quoted: true }, start, end: self.pos });
                continue;
            }
            if b.is_ascii_digit() {
                self.pos += 1;
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphanumeric() || c == b'.' || c == b'_' {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                out.push(SqlToken { kind: SqlTokKind::NumberLit, start, end: self.pos });
                continue;
            }
            if is_ident_start(b) {
                self.pos += 1;
                while let Some(c) = self.peek() {
                    if is_ident_continue(c) {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                let text = self.src[start..self.pos].to_string();
                out.push(SqlToken { kind: SqlTokKind::Ident { text, quoted: false }, start, end: self.pos });
                continue;
            }
            self.pos += 1;
            let kind = match b {
                b'(' => SqlTokKind::LParen,
                b')' => SqlTokKind::RParen,
                b',' => SqlTokKind::Comma,
                b';' => SqlTokKind::Semi,
                b'.' => SqlTokKind::Dot,
                other => SqlTokKind::Other(other as char),
            };
            out.push(SqlToken { kind, start, end: self.pos });
        }
        Ok(out)
    }

    fn skip_block_comment(&mut self) -> Result<(), ScanError> {
        self.pos += 2;
        let mut depth = 1usize;
        while self.pos < self.bytes.len() {
            if self.peek() == Some(b'/') && self.peek_at(1) == Some(b'*') {
                self.pos += 2;
                depth += 1;
                continue;
            }
            if self.peek() == Some(b'*') && self.peek_at(1) == Some(b'/') {
                self.pos += 2;
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
                continue;
            }
            self.pos += 1;
        }
        if self.tolerant {
            Ok(())
        } else {
            Err(ScanError::new(self.path, "Oavslutad blockkommentar /* i SQL-fil."))
        }
    }

    fn skip_single_quote(&mut self, c_escape: bool) -> Result<(), ScanError> {
        while let Some(b) = self.peek() {
            if c_escape && b == b'\\' {
                self.pos += if self.peek_at(1).is_some() { 2 } else { 1 };
                continue;
            }
            if b == b'\'' {
                self.pos += 1;
                if self.peek() == Some(b'\'') {
                    self.pos += 1;
                    continue;
                }
                return Ok(());
            }
            self.pos += 1;
        }
        if self.tolerant {
            Ok(())
        } else {
            Err(ScanError::new(self.path, "Oavslutad strängliteral '...' i SQL-fil."))
        }
    }

    fn dollar_tag_len(&self) -> Option<usize> {
        if self.peek() != Some(b'$') {
            return None;
        }
        if self.peek_at(1) == Some(b'$') {
            return Some(2);
        }
        let mut idx = 1usize;
        let first = self.peek_at(idx)?;
        if !(first.is_ascii_alphabetic() || first == b'_') {
            return None;
        }
        idx += 1;
        while let Some(b) = self.peek_at(idx) {
            if b == b'$' {
                return Some(idx + 1);
            }
            if b.is_ascii_alphanumeric() || b == b'_' {
                idx += 1;
            } else {
                return None;
            }
        }
        None
    }

    fn skip_dollar_quote(&mut self, tag_len: usize) -> Result<(), ScanError> {
        let tag = &self.bytes[self.pos - tag_len..self.pos];
        while self.pos + tag_len <= self.bytes.len() {
            if &self.bytes[self.pos..self.pos + tag_len] == tag {
                self.pos += tag_len;
                return Ok(());
            }
            self.pos += 1;
        }
        self.pos = self.bytes.len();
        if self.tolerant {
            Ok(())
        } else {
            Err(ScanError::new(self.path, "Oavslutad dollar-citerad sträng $tag$ i SQL-fil."))
        }
    }

    fn read_quoted_ident(&mut self, quote: u8) -> Result<String, ScanError> {
        self.pos += 1;
        let mut text = String::new();
        while let Some(b) = self.peek() {
            if b == quote {
                self.pos += 1;
                if self.peek() == Some(quote) {
                    self.pos += 1;
                    text.push(quote as char);
                    continue;
                }
                return Ok(text);
            }
            let ch_len = utf8_char_len(b);
            let end = (self.pos + ch_len).min(self.bytes.len());
            if let Ok(s) = std::str::from_utf8(&self.bytes[self.pos..end]) {
                text.push_str(s);
            }
            self.pos = end;
        }
        if self.tolerant {
            Ok(text)
        } else {
            Err(ScanError::new(self.path, "Oavslutad citerad identifierare i SQL-fil."))
        }
    }

    fn read_bracket_ident(&mut self) -> Result<String, ScanError> {
        self.pos += 1;
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b']' {
                let text = self.src[start..self.pos].to_string();
                self.pos += 1;
                return Ok(text);
            }
            self.pos += 1;
        }
        if self.tolerant {
            Ok(self.src[start..self.pos].to_string())
        } else {
            Err(ScanError::new(self.path, "Oavslutad identifierare [...] i SQL-fil."))
        }
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || !b.is_ascii()
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$') || !b.is_ascii()
}

fn utf8_char_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first < 0xE0 {
        2
    } else if first < 0xF0 {
        3
    } else {
        4
    }
}

pub(super) fn read_qualified_ident(tokens: &[SqlToken], pos: usize) -> Option<(String, String, usize)> {
    let first = tokens.get(pos)?;
    let name1 = ident_name(first)?;
    if tokens.get(pos + 1).is_some_and(|t| t.kind == SqlTokKind::Dot) {
        if let Some(second) = tokens.get(pos + 2).and_then(ident_name) {
            return Some((second.to_ascii_lowercase(), second.to_string(), pos + 3));
        }
    }
    Some((name1.to_ascii_lowercase(), name1.to_string(), pos + 1))
}

pub(super) fn ident_name(tok: &SqlToken) -> Option<&str> {
    match &tok.kind {
        SqlTokKind::Ident { text, .. } => Some(text.as_str()),
        _ => None,
    }
}

pub(super) fn unquoted_kw(tok: Option<&SqlToken>) -> Option<&'static str> {
    let SqlTokKind::Ident { text, quoted: false } = &tok?.kind else {
        return None;
    };
    Some(match text.to_ascii_uppercase().as_str() {
        "CREATE" => "CREATE",
        "OR" => "OR",
        "REPLACE" => "REPLACE",
        "TEMP" => "TEMP",
        "TEMPORARY" => "TEMPORARY",
        "UNLOGGED" => "UNLOGGED",
        "UNIQUE" => "UNIQUE",
        "CONCURRENTLY" => "CONCURRENTLY",
        "MATERIALIZED" => "MATERIALIZED",
        "VIRTUAL" => "VIRTUAL",
        "TABLE" => "TABLE",
        "VIEW" => "VIEW",
        "TRIGGER" => "TRIGGER",
        "INDEX" => "INDEX",
        "FUNCTION" => "FUNCTION",
        "IF" => "IF",
        "NOT" => "NOT",
        "EXISTS" => "EXISTS",
        "ONLY" => "ONLY",
        "AS" => "AS",
        "ON" => "ON",
        "BEFORE" => "BEFORE",
        "AFTER" => "AFTER",
        "OF" => "OF",
        "PRIMARY" => "PRIMARY",
        "FOREIGN" => "FOREIGN",
        "CHECK" => "CHECK",
        "CONSTRAINT" => "CONSTRAINT",
        "REFERENCES" => "REFERENCES",
        "WITH" => "WITH",
        "RECURSIVE" => "RECURSIVE",
        "FROM" => "FROM",
        "JOIN" => "JOIN",
        "INTO" => "INTO",
        "INSERT" => "INSERT",
        "UPDATE" => "UPDATE",
        "DELETE" => "DELETE",
        "ALTER" => "ALTER",
        "DROP" => "DROP",
        "TRUNCATE" => "TRUNCATE",
        "SELECT" => "SELECT",
        "SET" => "SET",
        "PRAGMA" => "PRAGMA",
        "IGNORE" => "IGNORE",
        "ABORT" => "ABORT",
        "FAIL" => "FAIL",
        "ROLLBACK" => "ROLLBACK",
        _ => return None,
    })
}

pub(super) fn is_kw(tokens: &[SqlToken], idx: usize, kw: &str) -> bool {
    unquoted_kw(tokens.get(idx)) == Some(kw)
}

pub(super) fn is_any_kw(tokens: &[SqlToken], idx: usize, kws: &[&str]) -> bool {
    unquoted_kw(tokens.get(idx)).is_some_and(|k| kws.contains(&k))
}

pub(super) fn is_sql_non_table_kw(lower: &str) -> bool {
    matches!(
        lower,
        "select"
            | "values"
            | "lateral"
            | "unnest"
            | "generate_series"
            | "json_each"
            | "sqlite_master"
            | "sqlite_schema"
            | "on"
            | "of"
            | "set"
            | "where"
            | "order"
            | "group"
    )
}

pub(super) fn skip_if_not_exists(tokens: &[SqlToken], pos: usize) -> usize {
    if is_kw(tokens, pos, "IF") && is_kw(tokens, pos + 1, "NOT") && is_kw(tokens, pos + 2, "EXISTS") {
        pos + 3
    } else {
        pos
    }
}

pub(super) fn skip_if_exists(tokens: &[SqlToken], pos: usize) -> usize {
    if is_kw(tokens, pos, "IF") && is_kw(tokens, pos + 1, "EXISTS") {
        pos + 2
    } else {
        pos
    }
}

pub(super) fn skip_only(tokens: &[SqlToken], pos: usize) -> usize {
    if is_kw(tokens, pos, "ONLY") { pos + 1 } else { pos }
}

pub(super) fn find_kw_pos(tokens: &[SqlToken], start: usize, kw: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(start) {
        match tok.kind {
            SqlTokKind::LParen => depth += 1,
            SqlTokKind::RParen => depth = depth.saturating_sub(1),
            _ if depth == 0 && unquoted_kw(Some(tok)) == Some(kw) => return Some(idx),
            _ => {}
        }
    }
    None
}

pub(super) fn find_kw_byte(tokens: &[SqlToken], start: usize, kw: &str) -> Option<usize> {
    let idx = find_kw_pos(tokens, start, kw)?;
    Some(tokens.get(idx.saturating_sub(1)).map_or(tokens[idx].end, |t| t.end))
}

pub(super) fn find_matching_rparen(tokens: &[SqlToken], lparen_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(lparen_idx) {
        match tok.kind {
            SqlTokKind::LParen => depth += 1,
            SqlTokKind::RParen => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn find_lparen_end(tokens: &[SqlToken], start: usize) -> Option<usize> {
    for idx in start..tokens.len() {
        if tokens[idx].kind == SqlTokKind::LParen {
            return find_matching_rparen(tokens, idx);
        }
    }
    None
}

pub(super) fn split_top_commas(tokens: &[SqlToken]) -> Vec<&[SqlToken]> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate() {
        match tok.kind {
            SqlTokKind::LParen => depth += 1,
            SqlTokKind::RParen => depth = depth.saturating_sub(1),
            SqlTokKind::Comma if depth == 0 => {
                out.push(&tokens[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        out.push(&tokens[start..]);
    }
    out
}
