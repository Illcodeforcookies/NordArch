use super::scanner_cs_lexer::{CsTokKind, CsToken};
use super::scanner_cs_refs::{
    find_matching, find_stmt_end, ident_text_at, is_cs_keyword, is_kw, is_verbatim_at, kw_at,
    skip_balanced_angles, skip_declaration_after_attrs, TEST_ATTRS,
};
use crate::schema::{LineIndex, StateSignal, StateSignalKind};

const FLAG_CLUSTER_THRESHOLD: usize = 4;

const MUTABLE_SHARED_TYPES: &[&str] = &[
    "Dictionary",
    "List",
    "HashSet",
    "ConcurrentDictionary",
    "ConcurrentBag",
    "ConcurrentQueue",
    "ConcurrentStack",
    "Queue",
    "Stack",
    "ObservableCollection",
    "LinkedList",
    "SortedDictionary",
    "SortedSet",
    "BlockingCollection",
    "Channel",
    "ThreadLocal",
    "AsyncLocal",
    "SemaphoreSlim",
    "Mutex",
    "ReaderWriterLockSlim",
    "StringBuilder",
];

const MEMBER_MODIFIERS: &[&str] = &[
    "public", "private", "internal", "protected", "static", "readonly", "const", "volatile",
    "new", "virtual", "override", "abstract", "sealed", "extern", "unsafe", "async", "required",
    "partial", "ref", "file",
];

struct TypeFrame {
    name: String,
    line: usize,
    bool_members: Vec<String>,
}

pub(super) fn extract_cs_state_signals(source: &str, tokens: &[CsToken]) -> Vec<StateSignal> {
    let index = LineIndex::from_source(source);
    let mut ctx = CsStateScanner {
        index: &index,
        tokens,
        signals: Vec::new(),
    };
    ctx.scan_range(0, tokens.len(), None);
    ctx.signals.sort();
    ctx.signals.dedup();
    ctx.signals
}

struct CsStateScanner<'a> {
    index: &'a LineIndex<'a>,
    tokens: &'a [CsToken],
    signals: Vec<StateSignal>,
}

impl<'a> CsStateScanner<'a> {
    fn scan_range(&mut self, start: usize, limit: usize, mut current_type: Option<&mut TypeFrame>) {
        let mut pos = start;
        while pos < limit {
            if matches!(self.tokens[pos].kind, CsTokKind::Semi) {
                pos += 1;
                continue;
            }
            if is_kw(self.tokens, pos, "namespace") {
                pos = self.skip_namespace_or_recurse(pos, limit);
                continue;
            }
            if matches!(self.tokens[pos].kind, CsTokKind::LBracket) {
                let (next_pos, is_test) = self.consume_attrs(pos, limit);
                pos = next_pos;
                if is_test {
                    skip_declaration_after_attrs(self.tokens, &mut pos, limit);
                    continue;
                }
            }
            if let Some(next_pos) = self.try_handle_type_decl(pos, limit) {
                pos = next_pos;
                continue;
            }
            if current_type.is_some() {
                if let Some(next_pos) = self.try_handle_member(pos, limit, current_type.as_deref_mut()) {
                    pos = next_pos;
                    continue;
                }
            }
            let stmt_end = find_stmt_end(self.tokens, pos, limit);
            self.scan_env_clock(pos, stmt_end);
            pos = stmt_end.max(pos + 1);
        }
    }

    fn skip_namespace_or_recurse(&mut self, start: usize, limit: usize) -> usize {
        let mut pos = start + 1;
        while pos < limit
            && !matches!(self.tokens[pos].kind, CsTokKind::Semi | CsTokKind::LBrace)
        {
            pos += 1;
        }
        if pos >= limit {
            return limit;
        }
        if matches!(self.tokens[pos].kind, CsTokKind::Semi) {
            return pos + 1;
        }
        let close = find_matching(self.tokens, pos, limit, &CsTokKind::LBrace, &CsTokKind::RBrace);
        self.scan_range(pos + 1, close, None);
        (close + 1).min(limit)
    }

    fn consume_attrs(&self, start: usize, limit: usize) -> (usize, bool) {
        let mut pos = start;
        let mut is_test = false;
        while pos < limit && matches!(self.tokens[pos].kind, CsTokKind::LBracket) {
            let close = find_matching(
                self.tokens,
                pos,
                limit,
                &CsTokKind::LBracket,
                &CsTokKind::RBracket,
            );
            for i in (pos + 1)..close {
                if let Some(name) = ident_text_at(self.tokens, i) {
                    let base = name.strip_suffix("Attribute").unwrap_or(name);
                    if TEST_ATTRS.contains(&base) {
                        is_test = true;
                    }
                }
            }
            pos = (close + 1).min(limit);
        }
        (pos, is_test)
    }

    fn try_handle_type_decl(&mut self, start: usize, limit: usize) -> Option<usize> {
        let mut pos = start;
        while pos < limit {
            let kw = kw_at(self.tokens, pos)?;
            if matches!(kw, "class" | "struct" | "record" | "interface" | "enum") {
                if kw == "record"
                    && (is_kw(self.tokens, pos + 1, "class")
                        || is_kw(self.tokens, pos + 1, "struct"))
                {
                    pos += 1;
                }
                let name = ident_text_at(self.tokens, pos + 1)?.to_string();
                let line = self.index.line_of_byte(self.tokens[pos + 1].start);
                let mut cur = pos + 2;
                while cur < limit
                    && !matches!(self.tokens[cur].kind, CsTokKind::LBrace | CsTokKind::Semi)
                {
                    if matches!(self.tokens[cur].kind, CsTokKind::LParen) {
                        let rp = find_matching(
                            self.tokens,
                            cur,
                            limit,
                            &CsTokKind::LParen,
                            &CsTokKind::RParen,
                        );
                        cur = rp + 1;
                        continue;
                    }
                    cur += 1;
                }
                if cur >= limit || matches!(self.tokens[cur].kind, CsTokKind::Semi) {
                    return Some((cur + 1).min(limit));
                }
                let close = find_matching(
                    self.tokens,
                    cur,
                    limit,
                    &CsTokKind::LBrace,
                    &CsTokKind::RBrace,
                );
                if matches!(kw, "class" | "struct" | "record") {
                    let mut frame = TypeFrame {
                        name,
                        line,
                        bool_members: Vec::new(),
                    };
                    self.scan_range(cur + 1, close, Some(&mut frame));
                    frame.bool_members.sort();
                    frame.bool_members.dedup();
                    if frame.bool_members.len() >= FLAG_CLUSTER_THRESHOLD {
                        let preview: Vec<&str> =
                            frame.bool_members.iter().take(6).map(String::as_str).collect();
                        self.signals.push(StateSignal {
                            kind: StateSignalKind::FlagCluster,
                            line: frame.line,
                            name: frame.name,
                            detail: preview.join(", "),
                            count: frame.bool_members.len(),
                        });
                    }
                } else if kw != "enum" {
                    self.scan_range(cur + 1, close, None);
                }
                return Some((close + 1).min(limit));
            }
            if MEMBER_MODIFIERS.contains(&kw) {
                pos += 1;
                continue;
            }
            return None;
        }
        None
    }

    fn try_handle_member(
        &mut self,
        start: usize,
        limit: usize,
        frame: Option<&mut TypeFrame>,
    ) -> Option<usize> {
        let mut pos = start;
        let mut has_static = false;
        let mut has_readonly = false;
        let mut has_const = false;
        let mut skip_kind = false;
        while pos < limit {
            let Some(kw) = kw_at(self.tokens, pos) else {
                break;
            };
            if matches!(kw, "event" | "delegate" | "operator" | "implicit" | "explicit") {
                skip_kind = true;
                pos += 1;
                continue;
            }
            if !MEMBER_MODIFIERS.contains(&kw) {
                break;
            }
            match kw {
                "static" => has_static = true,
                "readonly" => has_readonly = true,
                "const" => has_const = true,
                _ => {}
            }
            pos += 1;
        }
        let type_start = pos;
        let end = find_stmt_end(self.tokens, start, limit);
        self.scan_env_clock(start, end);
        if skip_kind || has_const || pos >= end {
            return None;
        }
        let member_info = self.parse_field_or_prop(type_start, end);
        if let Some((type_idents, name, name_idx, is_get_only, is_expr_arrow)) = member_info {
            let line = self.index.line_of_byte(self.tokens[name_idx].start);
            if let Some(tf) = frame {
                if type_idents.len() == 1 && matches!(type_idents[0].as_str(), "bool" | "Boolean") {
                    tf.bool_members.push(name.clone());
                }
            }
            if has_static {
                if has_readonly {
                    if let Some(mut_ty) = type_idents
                        .iter()
                        .find(|id| MUTABLE_SHARED_TYPES.contains(&id.as_str()))
                    {
                        self.signals.push(StateSignal {
                            kind: StateSignalKind::GlobalShared,
                            line,
                            name,
                            detail: format!("static readonly {mut_ty}"),
                            count: 0,
                        });
                    }
                } else if !is_get_only && !is_expr_arrow {
                    self.signals.push(StateSignal {
                        kind: StateSignalKind::GlobalMutable,
                        line,
                        name,
                        detail: "static".to_string(),
                        count: 0,
                    });
                }
            }
            return Some(end.max(start + 1));
        }
        None
    }

    fn parse_field_or_prop(
        &self,
        type_start: usize,
        end: usize,
    ) -> Option<(Vec<String>, String, usize, bool, bool)> {
        let mut cur = type_start;
        let mut type_idents = Vec::new();
        let mut last_ident: Option<(String, usize)> = None;
        while cur < end {
            match &self.tokens[cur].kind {
                CsTokKind::Eq
                    if cur + 1 < end && matches!(self.tokens[cur + 1].kind, CsTokKind::Eq) =>
                {
                    return None;
                }
                CsTokKind::Semi | CsTokKind::Eq | CsTokKind::EqArrow | CsTokKind::LBrace => break,
                CsTokKind::LParen => return None,
                CsTokKind::Lt => {
                    let after = skip_balanced_angles(self.tokens, cur, end);
                    if after <= cur {
                        return None;
                    }
                    for i in (cur + 1)..after.saturating_sub(1) {
                        if let Some(t) = ident_text_at(self.tokens, i) {
                            type_idents.push(t.to_string());
                        }
                    }
                    cur = after;
                    continue;
                }
                CsTokKind::Ident { text, .. } => {
                    if is_kw(self.tokens, cur, "operator")
                        || is_kw(self.tokens, cur, "this")
                        || is_kw(self.tokens, cur, "delegate")
                        || is_kw(self.tokens, cur, "event")
                    {
                        return None;
                    }
                    if let Some((prev, _)) = last_ident.replace((text.clone(), cur)) {
                        type_idents.push(prev);
                    }
                }
                CsTokKind::Dot | CsTokKind::LBracket | CsTokKind::RBracket | CsTokKind::Comma => {}
                CsTokKind::OtherPunct('?') => {}
                _ => return None,
            }
            cur += 1;
        }
        let (name, name_idx) = last_ident?;
        if !is_verbatim_at(self.tokens, name_idx) && is_cs_keyword(&name) {
            return None;
        }
        if type_idents.is_empty() || cur >= end {
            return None;
        }
        let is_expr_arrow = matches!(self.tokens[cur].kind, CsTokKind::EqArrow);
        let is_get_only = if matches!(self.tokens[cur].kind, CsTokKind::LBrace) {
            let close = find_matching(self.tokens, cur, end, &CsTokKind::LBrace, &CsTokKind::RBrace);
            let has_get = (cur + 1..close).any(|i| is_kw(self.tokens, i, "get"));
            let has_set = (cur + 1..close).any(|i| is_kw(self.tokens, i, "set"));
            has_get && !has_set
        } else {
            false
        };
        Some((type_idents, name, name_idx, is_get_only, is_expr_arrow))
    }

    fn scan_env_clock(&mut self, start: usize, end: usize) {
        let mut i = start;
        while i < end {
            if is_kw(self.tokens, i, "new")
                && ident_text_at(self.tokens, i + 1) == Some("Random")
                && matches!(self.tokens.get(i + 2).map(|t| &t.kind), Some(CsTokKind::LParen))
            {
                self.signals.push(StateSignal {
                    kind: StateSignalKind::EnvClockRandom,
                    line: self.index.line_of_byte(self.tokens[i].start),
                    name: "new Random".to_string(),
                    detail: "new Random()".to_string(),
                    count: 0,
                });
            } else if i + 2 < end
                && matches!(self.tokens[i + 1].kind, CsTokKind::Dot)
            {
                if let (Some(obj), Some(mem)) = (
                    ident_text_at(self.tokens, i),
                    ident_text_at(self.tokens, i + 2),
                ) {
                    let hit = matches!(
                        (obj, mem),
                        ("DateTime", "Now" | "UtcNow" | "Today")
                            | ("DateTimeOffset", "Now" | "UtcNow")
                            | (
                                "Environment",
                                "GetEnvironmentVariable"
                                    | "GetEnvironmentVariables"
                                    | "SetEnvironmentVariable"
                            )
                            | ("Random", "Shared")
                    );
                    if hit {
                        let label = format!("{obj}.{mem}");
                        self.signals.push(StateSignal {
                            kind: StateSignalKind::EnvClockRandom,
                            line: self.index.line_of_byte(self.tokens[i].start),
                            name: label.clone(),
                            detail: label,
                            count: 0,
                        });
                    }
                }
            }
            i += 1;
        }
    }
}
