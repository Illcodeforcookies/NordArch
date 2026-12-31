use super::analyzer_guard_strip_ctx::{is_ident_byte, StripCtx};

pub(super) fn strip_ts(ctx: &mut StripCtx<'_>, stop_at_brace: bool) {
    let mut brace_depth = 0usize;
    while let Some(b) = ctx.peek(0) {
        if stop_at_brace {
            if b == b'{' {
                brace_depth += 1;
            } else if b == b'}' {
                if brace_depth == 0 {
                    ctx.push_byte(b, false);
                    return;
                }
                brace_depth -= 1;
            }
        }
        if b == b'/' && ctx.peek(1) == Some(b'/') {
            ctx.strip_line_comment(2);
        } else if b == b'/' && ctx.peek(1) == Some(b'*') {
            ctx.strip_block_comment(false);
        } else if b == b'`' {
            strip_ts_template(ctx);
        } else if b == b'"' || b == b'\'' {
            ctx.strip_quoted_string(b, false);
        } else {
            ctx.push_byte(b, false);
        }
    }
}

fn strip_ts_template(ctx: &mut StripCtx<'_>) {
    let mask = ctx.strip_strings;
    ctx.push_byte(b'`', mask);
    while let Some(b) = ctx.peek(0) {
        if b == b'\\' && ctx.peek(1).is_some() {
            ctx.push_byte(b, mask);
            let next = ctx.bytes[ctx.i];
            ctx.push_byte(next, mask);
            continue;
        }
        if b == b'$' && ctx.peek(1) == Some(b'{') {
            ctx.push_byte(b'$', false);
            ctx.push_byte(b'{', false);
            strip_ts(ctx, true);
            continue;
        }
        if b == b'`' {
            ctx.push_byte(b'`', mask);
            break;
        }
        ctx.push_byte(b, mask);
    }
}

pub(super) fn strip_python(ctx: &mut StripCtx<'_>, stop_at_brace: Option<usize>) {
    let mut brace_depth = 0usize;
    while let Some(b) = ctx.peek(0) {
        if stop_at_brace.is_some() {
            if b == b'{' {
                brace_depth += 1;
            } else if b == b'}' {
                if brace_depth == 0 {
                    ctx.push_byte(b, false);
                    return;
                }
                brace_depth -= 1;
            }
        }
        if b == b'#' {
            ctx.strip_line_comment(1);
            continue;
        }
        if let Some((prefix_len, quote, is_f, is_raw)) = match_python_string_start(ctx) {
            let is_triple = ctx.peek(prefix_len + 1) == Some(quote)
                && ctx.peek(prefix_len + 2) == Some(quote);
            for _ in 0..prefix_len {
                ctx.push_byte(ctx.bytes[ctx.i], ctx.strip_strings);
            }
            strip_python_string(ctx, quote, is_triple, is_f, is_raw);
            continue;
        }
        ctx.push_byte(b, false);
    }
}

fn match_python_string_start(ctx: &StripCtx<'_>) -> Option<(usize, u8, bool, bool)> {
    let b = ctx.peek(0)?;
    if b == b'"' || b == b'\'' {
        return Some((0, b, false, false));
    }
    if ctx.prev_is_ident() {
        return None;
    }
    let mut len = 0usize;
    let mut is_f = false;
    let mut is_raw = false;
    while len < 2 {
        let Some(ch) = ctx.peek(len) else { break; };
        match ch.to_ascii_lowercase() {
            b'f' => is_f = true,
            b'r' => is_raw = true,
            b'b' | b'u' => {}
            _ => break,
        }
        len += 1;
    }
    if len == 0 {
        return None;
    }
    let q = ctx.peek(len)?;
    if q == b'"' || q == b'\'' {
        Some((len, q, is_f, is_raw))
    } else {
        None
    }
}

fn strip_python_string(
    ctx: &mut StripCtx<'_>,
    quote: u8,
    triple: bool,
    is_f: bool,
    is_raw: bool,
) {
    let mask = ctx.strip_strings;
    let delim = if triple { 3 } else { 1 };
    for _ in 0..delim {
        ctx.push_byte(quote, mask);
    }
    while let Some(b) = ctx.peek(0) {
        if !is_raw && b == b'\\' && ctx.peek(1).is_some() {
            ctx.push_byte(b, mask);
            let next = ctx.bytes[ctx.i];
            ctx.push_byte(next, mask);
            continue;
        }
        if is_f && b == b'{' {
            if ctx.peek(1) == Some(b'{') {
                ctx.push_byte(b'{', mask);
                ctx.push_byte(b'{', mask);
                continue;
            }
            ctx.push_byte(b'{', false);
            strip_python(ctx, Some(0));
            continue;
        }
        if is_f && b == b'}' && ctx.peek(1) == Some(b'}') {
            ctx.push_byte(b'}', mask);
            ctx.push_byte(b'}', mask);
            continue;
        }
        if b == quote {
            if triple {
                if ctx.peek(1) == Some(quote) && ctx.peek(2) == Some(quote) {
                    for _ in 0..3 {
                        ctx.push_byte(quote, mask);
                    }
                    break;
                }
            } else {
                ctx.push_byte(quote, mask);
                break;
            }
        }
        if !triple && b == b'\n' {
            break;
        }
        ctx.push_byte(b, mask);
    }
}

pub(super) fn strip_sql(ctx: &mut StripCtx<'_>) {
    while let Some(b) = ctx.peek(0) {
        if b == b'-' && ctx.peek(1) == Some(b'-') {
            ctx.strip_line_comment(2);
        } else if b == b'/' && ctx.peek(1) == Some(b'*') {
            ctx.strip_block_comment(false);
        } else if b == b'\'' {
            let mask = ctx.strip_strings;
            ctx.push_byte(b'\'', mask);
            while let Some(cur) = ctx.peek(0) {
                if cur == b'\'' {
                    ctx.push_byte(b'\'', mask);
                    if ctx.peek(0) == Some(b'\'') {
                        ctx.push_byte(b'\'', mask);
                        continue;
                    }
                    break;
                }
                ctx.push_byte(cur, mask);
            }
        } else if b == b'$' {
            if let Some(tag_len) = match_sql_dollar_tag(ctx.bytes, ctx.i) {
                let mask = ctx.strip_strings;
                let tag_vec = ctx.bytes[ctx.i..ctx.i + tag_len].to_vec();
                for _ in 0..tag_len {
                    ctx.push_byte(ctx.bytes[ctx.i], mask);
                }
                while let Some(cur) = ctx.peek(0) {
                    if ctx.bytes[ctx.i..].starts_with(&tag_vec) {
                        for _ in 0..tag_len {
                            ctx.push_byte(ctx.bytes[ctx.i], mask);
                        }
                        break;
                    }
                    ctx.push_byte(cur, mask);
                }
            } else {
                ctx.push_byte(b, false);
            }
        } else {
            ctx.push_byte(b, false);
        }
    }
}

fn match_sql_dollar_tag(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'$') {
        return None;
    }
    let mut j = start + 1;
    while let Some(&b) = bytes.get(j) {
        if b == b'$' {
            return Some(j - start + 1);
        }
        if j == start + 1 {
            if !(b.is_ascii_alphabetic() || b == b'_') {
                return None;
            }
        } else if !is_ident_byte(b) {
            return None;
        }
        j += 1;
    }
    None
}

pub(super) fn strip_xml_comments(ctx: &mut StripCtx<'_>) {
    let mask = ctx.strip_comments;
    while let Some(b) = ctx.peek(0) {
        if ctx.bytes[ctx.i..].starts_with(b"<!--") {
            for _ in 0..4 {
                ctx.push_byte(ctx.bytes[ctx.i], mask);
            }
            while let Some(cur) = ctx.peek(0) {
                if ctx.bytes[ctx.i..].starts_with(b"-->") {
                    for _ in 0..3 {
                        ctx.push_byte(ctx.bytes[ctx.i], mask);
                    }
                    break;
                }
                ctx.push_byte(cur, mask);
            }
        } else {
            ctx.push_byte(b, false);
        }
    }
}

pub(super) fn strip_fallback(ctx: &mut StripCtx<'_>, allow_hash: bool) {
    while let Some(b) = ctx.peek(0) {
        if allow_hash && b == b'#' {
            ctx.strip_line_comment(1);
        } else if b == b'/' && ctx.peek(1) == Some(b'/') {
            ctx.strip_line_comment(2);
        } else if b == b'/' && ctx.peek(1) == Some(b'*') {
            ctx.strip_block_comment(false);
        } else if b == b'"' || b == b'\'' {
            ctx.strip_quoted_string(b, false);
        } else {
            ctx.push_byte(b, false);
        }
    }
}
