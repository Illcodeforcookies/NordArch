use super::analyzer_guard_strip_ctx::StripCtx;
use super::analyzer_guard_strip_misc::{
    strip_fallback, strip_python, strip_sql, strip_ts, strip_xml_comments,
};

pub fn detect_guard_language(rel_path: &str) -> Option<&'static str> {
    let lower = rel_path.to_ascii_lowercase();
    if lower.ends_with(".cs") {
        Some("csharp")
    } else if lower.ends_with(".rs") {
        Some("rust")
    } else if lower.ends_with(".py") {
        Some("python")
    } else if lower.ends_with(".ts")
        || lower.ends_with(".tsx")
        || lower.ends_with(".mts")
        || lower.ends_with(".cts")
    {
        Some("typescript")
    } else if lower.ends_with(".js")
        || lower.ends_with(".jsx")
        || lower.ends_with(".mjs")
        || lower.ends_with(".cjs")
    {
        Some("javascript")
    } else if lower.ends_with(".sql") {
        Some("sql")
    } else if lower.ends_with(".axaml") || lower.ends_with(".xaml") {
        Some("axaml")
    } else if lower.ends_with(".ps1")
        || lower.ends_with(".sh")
        || lower.ends_with(".toml")
        || lower.ends_with(".yaml")
        || lower.ends_with(".yml")
    {
        Some("hash_comment")
    } else {
        None
    }
}

/// Sanitize source code by replacing comments (and optionally string literals)
/// with ASCII spaces while strictly preserving every newline and byte length so
/// line numbers and byte offsets match the original file 1:1.
pub fn sanitize_source(
    language: Option<&str>,
    source: &str,
    strip_comments: bool,
    strip_strings: bool,
) -> String {
    if !strip_comments && !strip_strings {
        return source.to_string();
    }
    let bytes = source.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut ctx = StripCtx {
        bytes,
        out: &mut out,
        i: 0,
        strip_comments,
        strip_strings,
    };

    match language.unwrap_or("") {
        "csharp" => strip_csharp(&mut ctx, false),
        "rust" => strip_rust(&mut ctx),
        "typescript" | "javascript" => strip_ts(&mut ctx, false),
        "python" => strip_python(&mut ctx, None),
        "sql" => strip_sql(&mut ctx),
        "axaml" => strip_xml_comments(&mut ctx),
        "hash_comment" => strip_fallback(&mut ctx, true),
        _ => strip_fallback(&mut ctx, false),
    }

    String::from_utf8(out).expect("sanitize_source preserves UTF-8 validity")
}

fn strip_csharp(ctx: &mut StripCtx<'_>, stop_at_brace: bool) {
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
        } else if b == b'"' && ctx.peek(1) == Some(b'"') && ctx.peek(2) == Some(b'"') {
            strip_csharp_raw_string(ctx, 0);
        } else if b == b'$' {
            let mut dollars = 0usize;
            while ctx.peek(dollars) == Some(b'$') {
                dollars += 1;
            }
            if ctx.peek(dollars) == Some(b'@') && ctx.peek(dollars + 1) == Some(b'"') {
                for _ in 0..=dollars {
                    ctx.push_byte(ctx.bytes[ctx.i], ctx.strip_strings);
                }
                strip_csharp_interp_string(ctx, true);
            } else if ctx.peek(dollars) == Some(b'"') {
                if ctx.peek(dollars + 1) == Some(b'"') && ctx.peek(dollars + 2) == Some(b'"') {
                    strip_csharp_raw_string(ctx, dollars);
                } else {
                    for _ in 0..dollars {
                        ctx.push_byte(ctx.bytes[ctx.i], ctx.strip_strings);
                    }
                    strip_csharp_interp_string(ctx, false);
                }
            } else {
                ctx.push_byte(b, false);
            }
        } else if b == b'@' && ctx.peek(1) == Some(b'$') && ctx.peek(2) == Some(b'"') {
            ctx.push_byte(b'@', ctx.strip_strings);
            ctx.push_byte(b'$', ctx.strip_strings);
            strip_csharp_interp_string(ctx, true);
        } else if b == b'@' && ctx.peek(1) == Some(b'"') {
            ctx.push_byte(b'@', ctx.strip_strings);
            strip_csharp_verbatim_string(ctx);
        } else if b == b'"' || b == b'\'' {
            ctx.strip_quoted_string(b, false);
        } else {
            ctx.push_byte(b, false);
        }
    }
}

fn strip_csharp_verbatim_string(ctx: &mut StripCtx<'_>) {
    let mask = ctx.strip_strings;
    ctx.push_byte(b'"', mask);
    while let Some(b) = ctx.peek(0) {
        if b == b'"' {
            ctx.push_byte(b'"', mask);
            if ctx.peek(0) == Some(b'"') {
                ctx.push_byte(b'"', mask);
                continue;
            }
            break;
        }
        ctx.push_byte(b, mask);
    }
}

fn strip_csharp_interp_string(ctx: &mut StripCtx<'_>, verbatim: bool) {
    let mask = ctx.strip_strings;
    ctx.push_byte(b'"', mask);
    while let Some(b) = ctx.peek(0) {
        if b == b'{' {
            if ctx.peek(1) == Some(b'{') {
                ctx.push_byte(b'{', mask);
                ctx.push_byte(b'{', mask);
                continue;
            }
            ctx.push_byte(b'{', false);
            strip_csharp(ctx, true);
            continue;
        }
        if b == b'}' && ctx.peek(1) == Some(b'}') {
            ctx.push_byte(b'}', mask);
            ctx.push_byte(b'}', mask);
            continue;
        }
        if verbatim {
            if b == b'"' {
                ctx.push_byte(b'"', mask);
                if ctx.peek(0) == Some(b'"') {
                    ctx.push_byte(b'"', mask);
                    continue;
                }
                break;
            }
        } else {
            if b == b'\\' && ctx.peek(1).is_some() {
                ctx.push_byte(b, mask);
                let next = ctx.bytes[ctx.i];
                ctx.push_byte(next, mask);
                continue;
            }
            if b == b'"' {
                ctx.push_byte(b'"', mask);
                break;
            }
            if b == b'\n' {
                break;
            }
        }
        ctx.push_byte(b, mask);
    }
}

fn strip_csharp_raw_string(ctx: &mut StripCtx<'_>, dollars: usize) {
    let mask = ctx.strip_strings;
    for _ in 0..dollars {
        ctx.push_byte(b'$', mask);
    }
    let mut q_count = 0usize;
    while ctx.peek(q_count) == Some(b'"') {
        q_count += 1;
    }
    for _ in 0..q_count {
        ctx.push_byte(b'"', mask);
    }
    while let Some(b) = ctx.peek(0) {
        if b == b'"' {
            let mut run = 0usize;
            while ctx.peek(run) == Some(b'"') {
                run += 1;
            }
            for _ in 0..run {
                ctx.push_byte(b'"', mask);
            }
            if run >= q_count {
                break;
            }
            continue;
        }
        if dollars > 0 && b == b'{' {
            let mut open_run = 0usize;
            while ctx.peek(open_run) == Some(b'{') {
                open_run += 1;
            }
            if open_run >= dollars {
                for _ in 0..open_run {
                    ctx.push_byte(b'{', false);
                }
                strip_csharp(ctx, true);
                for _ in 1..dollars {
                    if ctx.peek(0) == Some(b'}') {
                        ctx.push_byte(b'}', false);
                    }
                }
                continue;
            }
        }
        ctx.push_byte(b, mask);
    }
}

fn strip_rust(ctx: &mut StripCtx<'_>) {
    while let Some(b) = ctx.peek(0) {
        if b == b'/' && ctx.peek(1) == Some(b'/') {
            ctx.strip_line_comment(2);
        } else if b == b'/' && ctx.peek(1) == Some(b'*') {
            ctx.strip_block_comment(true);
        } else if try_strip_rust_raw_string(ctx) {
            continue;
        } else if (b == b'b' || b == b'c') && ctx.peek(1) == Some(b'"') && !ctx.prev_is_ident() {
            ctx.push_byte(b, ctx.strip_strings);
            ctx.strip_quoted_string(b'"', true);
        } else if b == b'"' {
            ctx.strip_quoted_string(b'"', true);
        } else if b == b'b' && ctx.peek(1) == Some(b'\'') && !ctx.prev_is_ident() {
            if let Some(end) = rust_char_literal_end(ctx.bytes, ctx.i + 1) {
                let mask = ctx.strip_strings;
                while ctx.i < end {
                    ctx.push_byte(ctx.bytes[ctx.i], mask);
                }
            } else {
                ctx.push_byte(b, false);
            }
        } else if b == b'\'' {
            if let Some(end) = rust_char_literal_end(ctx.bytes, ctx.i) {
                let mask = ctx.strip_strings;
                while ctx.i < end {
                    ctx.push_byte(ctx.bytes[ctx.i], mask);
                }
            } else {
                // Rust lifetime like `'a` or `'static` — preserve untouched.
                ctx.push_byte(b'\'', false);
            }
        } else {
            ctx.push_byte(b, false);
        }
    }
}

fn try_strip_rust_raw_string(ctx: &mut StripCtx<'_>) -> bool {
    if ctx.prev_is_ident() {
        return false;
    }
    let b = ctx.bytes[ctx.i];
    let r_off = if b == b'r' {
        0
    } else if (b == b'b' || b == b'c') && ctx.peek(1) == Some(b'r') {
        1
    } else {
        return false;
    };
    let mut hashes = 0usize;
    while ctx.peek(r_off + 1 + hashes) == Some(b'#') {
        hashes += 1;
    }
    if ctx.peek(r_off + 1 + hashes) != Some(b'"') {
        return false;
    }
    let mask = ctx.strip_strings;
    for _ in 0..(r_off + 2 + hashes) {
        ctx.push_byte(ctx.bytes[ctx.i], mask);
    }
    while let Some(cur) = ctx.peek(0) {
        if cur == b'"' {
            let mut matched = true;
            for h in 0..hashes {
                if ctx.peek(1 + h) != Some(b'#') {
                    matched = false;
                    break;
                }
            }
            ctx.push_byte(b'"', mask);
            if matched {
                for _ in 0..hashes {
                    ctx.push_byte(b'#', mask);
                }
                break;
            }
            continue;
        }
        ctx.push_byte(cur, mask);
    }
    true
}

fn rust_char_literal_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'\'') {
        return None;
    }
    let first = *bytes.get(start + 1)?;
    if first == b'\\' {
        let esc = *bytes.get(start + 2)?;
        if esc == b'x' {
            if bytes.get(start + 3)?.is_ascii_hexdigit()
                && bytes.get(start + 4)?.is_ascii_hexdigit()
                && bytes.get(start + 5) == Some(&b'\'')
            {
                return Some(start + 6);
            }
            return None;
        }
        if esc == b'u' && bytes.get(start + 3) == Some(&b'{') {
            let mut j = start + 4;
            let mut digits = 0usize;
            while let Some(&b) = bytes.get(j) {
                if b == b'}' {
                    return ((1..=6).contains(&digits) && bytes.get(j + 1) == Some(&b'\''))
                        .then_some(j + 2);
                }
                if !b.is_ascii_hexdigit() && b != b'_' {
                    return None;
                }
                if b != b'_' {
                    digits += 1;
                }
                j += 1;
            }
            return None;
        }
        return (bytes.get(start + 3) == Some(&b'\'')).then_some(start + 4);
    }
    if first == b'\'' || first == b'\n' || first == b'\r' {
        return None;
    }
    let width = if first < 0x80 {
        1
    } else if first & 0xE0 == 0xC0 {
        2
    } else if first & 0xF0 == 0xE0 {
        3
    } else if first & 0xF8 == 0xF0 {
        4
    } else {
        return None;
    };
    let close_idx = start + 1 + width;
    (bytes.get(close_idx) == Some(&b'\'')).then_some(close_idx + 1)
}
