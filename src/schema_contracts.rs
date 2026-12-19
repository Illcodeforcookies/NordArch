use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ContractKind {
    Function,
    Class,
    Struct,
    Enum,
    Interface,
    Trait,
    Record,
    Type,
    Const,
    Method,
    Property,
    Field,
    Table,
    View,
    Trigger,
    Index,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContractMember {
    pub name: String,
    pub kind: ContractKind,
    pub line: usize,
    pub signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContractItem {
    pub name: String,
    pub kind: ContractKind,
    pub line: usize,
    pub signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<ContractMember>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentStyle {
    Hash,
    Slash,
    SqlDash,
}

pub struct LineIndex<'a> {
    src: &'a str,
    line_starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    pub fn from_source(src: &'a str) -> Self {
        let mut line_starts = vec![0usize];
        for (idx, b) in src.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        Self { src, line_starts }
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    pub fn line_of_byte(&self, offset: usize) -> usize {
        let clamped = offset.min(self.src.len());
        match self.line_starts.binary_search(&clamped) {
            Ok(i) => i + 1,
            Err(i) => i.max(1),
        }
    }

    pub fn line_range(&self, line_1based: usize) -> Option<(usize, usize)> {
        if line_1based == 0 || line_1based > self.line_starts.len() {
            return None;
        }
        let start = self.line_starts[line_1based - 1];
        let mut end = self
            .line_starts
            .get(line_1based)
            .map(|next| next.saturating_sub(1))
            .unwrap_or(self.src.len());
        if end > start && self.src.as_bytes().get(end - 1) == Some(&b'\r') {
            end -= 1;
        }
        Some((start, end))
    }

    pub fn line_text(&self, line_1based: usize) -> Option<&'a str> {
        let (start, end) = self.line_range(line_1based)?;
        self.src.get(start..end)
    }

    pub fn byte_at_line_col(&self, line_1based: usize, col_0based: usize) -> Option<usize> {
        let (start, end) = self.line_range(line_1based)?;
        let line = self.src.get(start..end)?;
        if col_0based == 0 {
            return Some(start);
        }
        match line.char_indices().nth(col_0based) {
            Some((rel, _)) => Some(start + rel),
            None => Some(end),
        }
    }

    pub fn slice_span(
        &self,
        start_line: usize,
        start_col: usize,
        end_line: usize,
        end_col: usize,
    ) -> Option<&'a str> {
        let start = self.byte_at_line_col(start_line, start_col)?;
        let end = self.byte_at_line_col(end_line, end_col)?;
        if end <= start {
            return None;
        }
        self.src.get(start..end)
    }

    pub fn slice_bytes(&self, start: usize, end: usize) -> Option<&'a str> {
        let s = start.min(self.src.len());
        let e = end.min(self.src.len());
        if e <= s {
            return None;
        }
        self.src.get(s..e)
    }
}

pub fn normalize_signature(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars + 4));
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    let trimmed = out.trim().trim_end_matches(['{', ':', ';']).trim();
    clip_chars(trimmed, max_chars.max(16))
}

pub fn extract_first_doc_line(raw: &str) -> Option<String> {
    let mut in_xml_tag = false;
    for line in raw.lines() {
        let mut s = line.trim();
        for prefix in ["///", "//!", "//", "/**", "/*", "*", "#", "--"] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.trim();
                break;
            }
        }
        if let Some(rest) = s.strip_suffix("*/") {
            s = rest.trim();
        }
        if s.starts_with("\"\"\"") || s.starts_with("'''") {
            s = s[3..].trim();
        }
        if s.ends_with("\"\"\"") || s.ends_with("'''") {
            s = s[..s.len().saturating_sub(3)].trim();
        }
        let cleaned = strip_simple_xml_tags(s, &mut in_xml_tag);
        let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty()
            && !collapsed.chars().all(|c| matches!(c, '-' | '=' | '*' | '/'))
        {
            return Some(clip_chars(&collapsed, 120));
        }
    }
    None
}

pub fn extract_preceding_comment(
    index: &LineIndex<'_>,
    decl_line: usize,
    style: CommentStyle,
) -> Option<String> {
    if decl_line <= 1 {
        return None;
    }
    let mut cur = decl_line - 1;
    // Hoppa över attribut/dekoratorer mellan kommentar och deklaration.
    while cur >= 1 {
        let trimmed = index.line_text(cur)?.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.starts_with('@')
            || trimmed.starts_with("#[")
            || (style == CommentStyle::Slash && trimmed.starts_with('[') && trimmed.ends_with(']'))
        {
            cur = cur.saturating_sub(1);
            continue;
        }
        break;
    }
    if cur == 0 {
        return None;
    }

    let first_above = index.line_text(cur)?.trim();
    match style {
        CommentStyle::Hash => read_line_comment_doc(index, cur, "#", Some("#[")),
        CommentStyle::SqlDash => {
            if first_above.starts_with("--") {
                read_line_comment_doc(index, cur, "--", None)
            } else if first_above.ends_with("*/") || first_above.starts_with("/*") {
                read_block_comment_doc(index, cur)
            } else {
                None
            }
        }
        CommentStyle::Slash => {
            if first_above.starts_with("//") {
                read_line_comment_doc(index, cur, "//", None)
            } else if first_above.ends_with("*/") || first_above.starts_with("/*") {
                read_block_comment_doc(index, cur)
            } else {
                None
            }
        }
    }
}

fn read_line_comment_doc(
    index: &LineIndex<'_>,
    mut cur: usize,
    prefix: &str,
    skip_prefix: Option<&str>,
) -> Option<String> {
    let first = index.line_text(cur)?.trim();
    if !first.starts_with(prefix) || skip_prefix.is_some_and(|sp| first.starts_with(sp)) {
        return None;
    }
    let mut lines = Vec::new();
    while cur >= 1 {
        let t = index.line_text(cur)?.trim();
        if t.starts_with(prefix) && !skip_prefix.is_some_and(|sp| t.starts_with(sp)) {
            lines.push(t);
            cur = cur.saturating_sub(1);
        } else {
            break;
        }
    }
    lines.reverse();
    extract_first_doc_line(&lines.join("\n"))
}

fn read_block_comment_doc(index: &LineIndex<'_>, mut cur: usize) -> Option<String> {
    let mut lines = Vec::new();
    while cur >= 1 {
        let t = index.line_text(cur)?.trim();
        lines.push(t);
        if t.starts_with("/*") {
            break;
        }
        cur = cur.saturating_sub(1);
    }
    lines.reverse();
    extract_first_doc_line(&lines.join("\n"))
}

pub fn normalize_ref_idents<I: IntoIterator<Item = String>>(items: I) -> Vec<String> {
    let mut out: Vec<String> = items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| s.chars().count() >= 2)
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn sort_contracts(contracts: &mut Vec<ContractItem>) {
    for item in contracts.iter_mut() {
        item.members.sort_by(|a, b| {
            (a.line, &a.name, a.kind, &a.signature).cmp(&(b.line, &b.name, b.kind, &b.signature))
        });
        item.members.dedup();
    }
    contracts.sort_by(|a, b| {
        (a.line, &a.name, a.kind, &a.signature).cmp(&(b.line, &b.name, b.kind, &b.signature))
    });
    contracts.dedup();
}

fn strip_simple_xml_tags(s: &str, in_tag: &mut bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = *in_tag;
    for ch in s.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    *in_tag = inside;
    out
}

fn clip_chars(s: &str, max_chars: usize) -> String {
    for (count, (idx, _)) in s.char_indices().enumerate() {
        if count == max_chars {
            let prefix = s[..idx].trim_end();
            return format!("{prefix}…");
        }
    }
    s.to_string()
}
