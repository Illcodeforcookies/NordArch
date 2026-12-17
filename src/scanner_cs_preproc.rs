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
pub(super) enum DirKind {
    If(String),
    Elif(String),
    Else,
    Endif,
    Other,
}

#[derive(Debug, Clone)]
pub(super) enum RawItem {
    Tok(CsToken),
    Dir(DirKind),
}

pub(super) fn strip_dir_kw<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(kw)?;
    (rest.is_empty() || rest.chars().next().is_some_and(|c| c.is_whitespace()))
        .then(|| rest.trim())
}

pub(super) fn resolve_directives(
    raw: &[RawItem],
    idx: &mut usize,
    stop_on_branch: bool,
) -> Vec<CsToken> {
    let mut out = Vec::new();
    while *idx < raw.len() {
        match &raw[*idx] {
            RawItem::Tok(t) => {
                out.push(t.clone());
                *idx += 1;
            }
            RawItem::Dir(DirKind::Other) => *idx += 1,
            RawItem::Dir(DirKind::Elif(_))
            | RawItem::Dir(DirKind::Else)
            | RawItem::Dir(DirKind::Endif) => {
                if stop_on_branch {
                    break;
                }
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
                        Some(RawItem::Dir(DirKind::Else)) => {
                            cur_enabled = true;
                            *idx += 1;
                        }
                        Some(RawItem::Dir(DirKind::Endif)) => {
                            *idx += 1;
                            break;
                        }
                        _ => break,
                    }
                }
                let active: Vec<&Vec<CsToken>> = branches
                    .iter()
                    .filter(|(en, _)| *en)
                    .map(|(_, toks)| toks)
                    .collect();
                if active.iter().all(|toks| braces_balanced(toks)) {
                    for toks in active {
                        out.extend(toks.iter().cloned());
                    }
                } else if let Some(first) = active.first() {
                    out.extend(first.iter().cloned());
                }
            }
        }
    }
    out
}

fn is_false_cond(cond: &str) -> bool {
    matches!(cond.trim(), "false" | "0")
}

fn braces_balanced(tokens: &[CsToken]) -> bool {
    let mut depth = 0isize;
    for t in tokens {
        match t.kind {
            CsTokKind::LBrace => depth += 1,
            CsTokKind::RBrace => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

pub(super) fn verify_delimiters(path: &str, tokens: &[CsToken]) -> Result<(), ScanError> {
    let mut stack: Vec<char> = Vec::new();
    for t in tokens {
        match t.kind {
            CsTokKind::LBrace => stack.push('{'),
            CsTokKind::LParen => stack.push('('),
            CsTokKind::LBracket => stack.push('['),
            CsTokKind::RBrace if stack.pop() != Some('{') => {
                return Err(ScanError::new(path, "Obalanserad '}' i C#-fil."))
            }
            CsTokKind::RParen if stack.pop() != Some('(') => {
                return Err(ScanError::new(path, "Obalanserad ')' i C#-fil."))
            }
            CsTokKind::RBracket if stack.pop() != Some('[') => {
                return Err(ScanError::new(path, "Obalanserad ']' i C#-fil."))
            }
            _ => {}
        }
    }
    if let Some(open) = stack.pop() {
        return Err(ScanError::new(path, format!("Oavslutad '{open}' i C#-fil.")));
    }
    Ok(())
}
