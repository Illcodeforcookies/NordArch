// Fallback-normaliserare för Python 3.12 PEP 701 f-strängar (rustpython-parser 0.4 stöder 3.11-grammatik).
// Bevarar exakt antal radbrytningar samt alla uttryck och symbolreferenser inne i {...}.

pub(super) fn normalize_pep701_fstrings(source: &str) -> Option<String> {
    let (out, changed) = rewrite_segment(source)?;
    if changed {
        Some(out)
    } else {
        None
    }
}

struct StringTok {
    end: usize,
    is_fstring: bool,
    exprs: Vec<String>,
}

fn rewrite_segment(s: &str) -> Option<(String, bool)> {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let mut paren_depth = 0usize;
    let mut changed = false;

    while i < s.len() {
        let b = bytes[i];
        if b == b'#' {
            let end = find_line_end(s, i);
            out.push_str(&s[i..end]);
            i = end;
            continue;
        }
        if matches!(b, b'(' | b'[' | b'{') {
            paren_depth += 1;
            out.push(b as char);
            i += 1;
            continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            paren_depth = paren_depth.saturating_sub(1);
            out.push(b as char);
            i += 1;
            continue;
        }

        if let Some(first) = scan_string_token(s, i) {
            let mut group_end = first.end;
            let mut has_fstring = first.is_fstring;
            let mut exprs = first.exprs;

            loop {
                let next_i = skip_implicit_concat_ws(s, group_end, paren_depth > 0);
                let Some(next_tok) = scan_string_token(s, next_i) else {
                    break;
                };
                has_fstring |= next_tok.is_fstring;
                exprs.extend(next_tok.exprs);
                group_end = next_tok.end;
            }

            if !has_fstring {
                out.push_str(&s[i..group_end]);
            } else {
                changed = true;
                let orig_newlines = count_newlines(&s[i..group_end]);
                emit_fstring_group(&mut out, &exprs, orig_newlines);
            }
            i = group_end;
            continue;
        }

        let ch = s[i..].chars().next()?;
        out.push(ch);
        i += ch.len_utf8();
    }

    Some((out, changed))
}

fn emit_fstring_group(out: &mut String, exprs: &[String], orig_newlines: usize) {
    if exprs.is_empty() {
        if orig_newlines == 0 {
            out.push_str("\"\"");
        } else {
            out.push_str("\"\"\"");
            for _ in 0..orig_newlines {
                out.push('\n');
            }
            out.push_str("\"\"\"");
        }
        return;
    }

    let mut emitted_newlines = 0usize;
    out.push('(');
    for (idx, expr) in exprs.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push('(');
        out.push_str(expr);
        emitted_newlines += count_newlines(expr);
        if ends_with_open_comment(expr) {
            out.push('\n');
            emitted_newlines += 1;
        }
        out.push(')');
    }
    out.push(',');
    for _ in 0..orig_newlines.saturating_sub(emitted_newlines) {
        out.push('\n');
    }
    out.push(')');
}

fn scan_string_token(s: &str, start: usize) -> Option<StringTok> {
    let bytes = s.as_bytes();
    if start >= s.len() {
        return None;
    }
    if start > 0 && is_ident_byte(bytes[start - 1]) {
        return None;
    }

    let mut i = start;
    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
        i += 1;
        if i - start > 2 {
            return None;
        }
    }
    let prefix = s[start..i].to_ascii_lowercase();
    let (is_fstring, is_raw) = match prefix.as_str() {
        "" | "u" | "b" => (false, false),
        "r" | "rb" | "br" => (false, true),
        "f" => (true, false),
        "rf" | "fr" => (true, true),
        _ => return None,
    };

    let quote = match_quote(s, i)?;
    let body_start = i + quote.len();

    if !is_fstring {
        let end = scan_plain_string_end(s, body_start, quote, is_raw)?;
        return Some(StringTok {
            end,
            is_fstring: false,
            exprs: Vec::new(),
        });
    }

    let mut exprs = Vec::new();
    let end = parse_fstring_body(s, body_start, quote, is_raw, &mut exprs)?;
    Some(StringTok {
        end,
        is_fstring: true,
        exprs,
    })
}

fn parse_fstring_body(
    s: &str,
    start: usize,
    quote: &str,
    is_raw: bool,
    exprs: &mut Vec<String>,
) -> Option<usize> {
    let bytes = s.as_bytes();
    let qbytes = quote.as_bytes();
    let is_triple = quote.len() == 3;
    let mut i = start;

    while i < bytes.len() {
        if bytes[i..].starts_with(qbytes) {
            return Some(i + qbytes.len());
        }
        let b = bytes[i];
        if b == b'\\' && !is_raw {
            let next_i = i + 1;
            let ch = s[next_i..].chars().next()?;
            i = next_i + ch.len_utf8();
            continue;
        }
        if b == b'\n' && !is_triple {
            return None;
        }
        if b == b'{' {
            if bytes.get(i + 1) == Some(&b'{') {
                i += 2;
                continue;
            }
            i = parse_expr_field(s, i + 1, exprs)?;
            continue;
        }
        if b == b'}' {
            if bytes.get(i + 1) == Some(&b'}') {
                i += 2;
                continue;
            }
            return None;
        }
        let ch = s[i..].chars().next()?;
        i += ch.len_utf8();
    }
    None
}

fn parse_expr_field(s: &str, start: usize, out_exprs: &mut Vec<String>) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = start;
    let mut paren_depth = 0usize;
    let mut lambda_pending_colon = false;
    let mut expr_end: Option<usize> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'#' {
            i = find_line_end(s, i);
            continue;
        }
        if let Some(tok) = scan_string_token(s, i) {
            i = tok.end;
            continue;
        }
        if matches!(b, b'(' | b'[' | b'{') {
            paren_depth += 1;
            i += 1;
            continue;
        }
        if matches!(b, b')' | b']') {
            if paren_depth == 0 {
                return None;
            }
            paren_depth -= 1;
            i += 1;
            continue;
        }
        if b == b'}' {
            if paren_depth > 0 {
                paren_depth -= 1;
                i += 1;
                continue;
            }
            let raw_expr = &s[start..expr_end.unwrap_or(i)];
            if raw_expr.trim().is_empty() {
                return None;
            }
            let (norm_expr, _) = rewrite_segment(raw_expr)?;
            out_exprs.push(norm_expr);
            return Some(i + 1);
        }

        if paren_depth == 0 {
            if is_lambda_keyword(s, i) {
                lambda_pending_colon = true;
                i += 6;
                continue;
            }
            if b == b':' {
                if lambda_pending_colon {
                    lambda_pending_colon = false;
                    i += 1;
                    continue;
                }
                if expr_end.is_none() {
                    expr_end = Some(i);
                }
                let raw_expr = &s[start..expr_end.unwrap_or(i)];
                if raw_expr.trim().is_empty() {
                    return None;
                }
                let (norm_expr, _) = rewrite_segment(raw_expr)?;
                out_exprs.push(norm_expr);
                return parse_format_spec(s, i + 1, out_exprs);
            }
            if b == b'!' && bytes.get(i + 1) != Some(&b'=') && expr_end.is_none() {
                expr_end = Some(i);
                i += 1;
                continue;
            }
            if b == b'='
                && !lambda_pending_colon
                && expr_end.is_none()
                && bytes.get(i + 1) != Some(&b'=')
                && !matches!(bytes.get(i.wrapping_sub(1)), Some(b'<' | b'>' | b'!' | b'=' | b':'))
            {
                expr_end = Some(i);
                i += 1;
                continue;
            }
        }

        let ch = s[i..].chars().next()?;
        i += ch.len_utf8();
    }
    None
}

fn parse_format_spec(s: &str, start: usize, out_exprs: &mut Vec<String>) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'{' {
            if bytes.get(i + 1) == Some(&b'{') {
                i += 2;
                continue;
            }
            i = parse_expr_field(s, i + 1, out_exprs)?;
            continue;
        }
        if b == b'}' {
            return Some(i + 1);
        }
        let ch = s[i..].chars().next()?;
        i += ch.len_utf8();
    }
    None
}

fn scan_plain_string_end(s: &str, start: usize, quote: &str, is_raw: bool) -> Option<usize> {
    let bytes = s.as_bytes();
    let qbytes = quote.as_bytes();
    let is_triple = quote.len() == 3;
    let mut i = start;

    while i < bytes.len() {
        if bytes[i..].starts_with(qbytes) {
            return Some(i + qbytes.len());
        }
        let b = bytes[i];
        if b == b'\\' {
            let next_i = i + 1;
            if is_raw && bytes.get(next_i).is_some_and(|&nb| nb == b'\n' || nb == b'\r') {
                i += 1;
                continue;
            }
            let ch = s[next_i..].chars().next()?;
            i = next_i + ch.len_utf8();
            continue;
        }
        if b == b'\n' && !is_triple {
            return None;
        }
        let ch = s[i..].chars().next()?;
        i += ch.len_utf8();
    }
    None
}

fn skip_implicit_concat_ws(s: &str, start: usize, allow_newlines: bool) -> usize {
    let bytes = s.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b' ' || b == b'\t' {
            i += 1;
        } else if b == b'\\' {
            if bytes.get(i + 1) == Some(&b'\n') {
                i += 2;
            } else if bytes.get(i + 1) == Some(&b'\r') && bytes.get(i + 2) == Some(&b'\n') {
                i += 3;
            } else {
                break;
            }
        } else if allow_newlines && (b == b'\n' || b == b'\r') {
            i += 1;
        } else if allow_newlines && b == b'#' {
            i = find_line_end(s, i);
        } else {
            break;
        }
    }
    i
}

fn match_quote(s: &str, i: usize) -> Option<&'static str> {
    let tail = &s[i..];
    if tail.starts_with("\"\"\"") {
        Some("\"\"\"")
    } else if tail.starts_with("'''") {
        Some("'''")
    } else if tail.starts_with('"') {
        Some("\"")
    } else if tail.starts_with('\'') {
        Some("'")
    } else {
        None
    }
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_lambda_keyword(s: &str, i: usize) -> bool {
    let bytes = s.as_bytes();
    if i > 0 && is_ident_byte(bytes[i - 1]) {
        return false;
    }
    if !bytes[i..].starts_with(b"lambda") {
        return false;
    }
    bytes.get(i + 6).is_none_or(|&b| !is_ident_byte(b))
}

fn ends_with_open_comment(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut in_comment = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_comment {
            if b == b'\n' {
                in_comment = false;
            }
            i += 1;
            continue;
        }
        if b == b'#' {
            in_comment = true;
            i += 1;
            continue;
        }
        if let Some(tok) = scan_string_token(s, i) {
            i = tok.end;
            continue;
        }
        let Some(ch) = s[i..].chars().next() else {
            break;
        };
        i += ch.len_utf8();
    }
    in_comment
}

fn find_line_end(s: &str, i: usize) -> usize {
    match s[i..].find('\n') {
        Some(rel) => i + rel,
        None => s.len(),
    }
}

fn count_newlines(s: &str) -> usize {
    s.as_bytes().iter().filter(|&&b| b == b'\n').count()
}
