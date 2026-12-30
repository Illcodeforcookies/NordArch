use super::schema_types::{is_safe_rel_path, is_valid_id, normalize_rel_path};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const DUPE_SKETCH_K: usize = 48;
pub const MIN_DUPE_TOKENS: u32 = 24;
pub const MIN_DUPE_LINES: usize = 5;
pub const DUPE_SHINGLE_N: usize = 4;
const MIN_UNIQUE_SHINGLES: usize = 10;

const GENERIC_STDLIB_CALLS: &[&str] = &[
    "push", "pop", "len", "is_empty", "iter", "into_iter", "collect", "clone",
    "to_string", "to_owned", "as_str", "unwrap", "expect", "ok", "err", "some",
    "none", "map", "and_then", "unwrap_or", "unwrap_or_else", "unwrap_or_default", "get", "insert",
    "remove", "contains", "new", "default", "from", "into", "format", "println",
    "eprintln", "write", "append", "extend", "keys", "values", "items", "add",
    "count", "tostring", "equals", "gethashcode", "tolist", "toarray", "any", "all",
    "first", "last", "log", "warn", "error", "entries", "foreach", "entry",
    "or_default", "or_insert", "or_insert_with", "trim", "trim_start", "trim_end", "trim_matches", "to_ascii_lowercase",
    "to_ascii_uppercase", "to_lowercase", "to_uppercase", "map_err", "ok_or", "ok_or_else", "as_deref", "as_ref",
    "as_mut", "as_slice", "as_bytes", "rsplit", "rsplit_once", "split", "split_once", "starts_with",
    "ends_with", "strip_prefix", "strip_suffix", "contains_key", "sort", "sort_by", "dedup", "filter",
    "filter_map", "find", "position", "take", "skip", "join", "min", "max",
    "cmp", "then_with", "enumerate", "saturating_add", "saturating_sub", "read_to_string", "exists", "is_file",
    "is_dir", "from_str", "to_string_pretty", "display", "fetch", "catch", "json", "then",
    "push_str", "clear", "copied", "cloned", "flatten", "is_some", "is_none", "is_some_and",
    "is_none_or", "fold", "sum", "zip", "chars", "bytes", "lines",
];

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum NormToken {
    If = 1,
    Else,
    For,
    While,
    Loop,
    Match,
    Case,
    Return,
    Break,
    Continue,
    Try,
    Catch,
    Throw,
    Await,
    Yield,
    Let,
    Assign,
    BinAdd,
    BinSub,
    BinMul,
    BinDiv,
    BinMod,
    BinEq,
    BinNe,
    BinOrd,
    BinLogic,
    BinBit,
    UnOp,
    Call,
    Member,
    Index,
    Lambda,
    LitStr,
    LitNum,
    LitBool,
    LitNull,
    Ident,
    StructLit,
    ArrayLit,
    BlockOpen,
    BlockClose,
    Comma,
    Question,
}

mod hex_u32_vec {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(values: &[u32], serializer: S) -> Result<S::Ok, S::Error> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(values.len() * 8);
        for &v in values {
            for shift in (0..8).rev() {
                out.push(HEX[((v >> (shift * 4)) & 0xf) as usize] as char);
            }
        }
        serializer.serialize_str(&out)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u32>, D::Error> {
        let s = String::deserialize(deserializer)?;
        let bytes = s.as_bytes();
        if !bytes.len().is_multiple_of(8) {
            return Err(serde::de::Error::custom("Ogiltig hex-längd för sketch"));
        }
        let mut out = Vec::with_capacity(bytes.len() / 8);
        for chunk in bytes.as_chunks::<8>().0 {
            let mut val = 0u32;
            for &b in chunk {
                let nibble = match b {
                    b'0'..=b'9' => (b - b'0') as u32,
                    b'a'..=b'f' => (b - b'a' + 10) as u32,
                    b'A'..=b'F' => (b - b'A' + 10) as u32,
                    _ => return Err(serde::de::Error::custom("Ogiltigt hex-tecken i sketch")),
                };
                val = (val << 4) | nibble;
            }
            out.push(val);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct FunctionFingerprint {
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "o", default, skip_serializing_if = "Option::is_none")]
    pub owner_type: Option<String>,
    #[serde(rename = "l")]
    pub line: usize,
    #[serde(rename = "e")]
    pub end_line: usize,
    #[serde(rename = "p")]
    pub is_public: bool,
    #[serde(rename = "pc")]
    pub param_count: u8,
    #[serde(rename = "tc")]
    pub token_count: u32,
    #[serde(rename = "h")]
    pub exact_hash: u64,
    #[serde(rename = "sk", default, skip_serializing_if = "Vec::is_empty", with = "hex_u32_vec")]
    pub sketch: Vec<u32>,
    #[serde(rename = "ct", default, skip_serializing_if = "Vec::is_empty")]
    pub call_targets: Vec<String>,
    #[serde(rename = "sh", default, skip_serializing_if = "String::is_empty")]
    pub shape: String,
    #[serde(rename = "dt", default, skip_serializing_if = "is_false")]
    pub is_dispatch_table: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn build_function_fingerprint(
    name: String,
    owner_type: Option<String>,
    line: usize,
    end_line: usize,
    is_public: bool,
    param_count: u8,
    shape: String,
    tokens: &[NormToken],
    raw_calls: &[String],
) -> Option<FunctionFingerprint> {
    let span_lines = end_line.saturating_sub(line).saturating_add(1);
    let token_count = tokens.len() as u32;
    if span_lines < MIN_DUPE_LINES || token_count < MIN_DUPE_TOKENS {
        return None;
    }
    if tokens.len() < DUPE_SHINGLE_N {
        return None;
    }

    let exact_hash = fnv1a_tokens(tokens);
    let mut unique_shingles: BTreeSet<u32> = BTreeSet::new();
    for win in tokens.windows(DUPE_SHINGLE_N) {
        let h = fnv1a_tokens(win);
        let mixed = splitmix64(h);
        unique_shingles.insert(((mixed >> 32) ^ (mixed & 0xffff_ffff)) as u32);
    }
    if unique_shingles.len() < MIN_UNIQUE_SHINGLES {
        return None;
    }
    let sketch: Vec<u32> = unique_shingles.into_iter().take(DUPE_SKETCH_K).collect();

    let call_targets = normalize_call_targets(raw_calls);
    let is_dispatch_table = (call_targets.len() <= 2 && looks_like_dispatch_table(tokens))
        || (call_targets.is_empty() && looks_like_data_preset(tokens));

    Some(FunctionFingerprint {
        name,
        owner_type,
        line,
        end_line,
        is_public,
        param_count,
        token_count,
        exact_hash,
        sketch,
        call_targets,
        shape,
        is_dispatch_table,
    })
}

fn looks_like_dispatch_table(tokens: &[NormToken]) -> bool {
    if tokens.is_empty() {
        return false;
    }
    let has_match = tokens
        .iter()
        .any(|t| matches!(t, NormToken::Match | NormToken::Case));
    let has_logic = tokens.iter().any(|t| {
        matches!(
            t,
            NormToken::If
                | NormToken::For
                | NormToken::While
                | NormToken::Loop
                | NormToken::Try
                | NormToken::Catch
                | NormToken::Let
                | NormToken::Assign
                | NormToken::BinAdd
                | NormToken::BinSub
                | NormToken::BinMul
                | NormToken::BinDiv
        )
    });
    if !has_match || has_logic {
        return false;
    }
    let table_count = tokens
        .iter()
        .filter(|t| {
            matches!(
                t,
                NormToken::Match
                    | NormToken::Case
                    | NormToken::LitStr
                    | NormToken::LitNum
                    | NormToken::Ident
                    | NormToken::Return
                    | NormToken::BlockOpen
                    | NormToken::BlockClose
                    | NormToken::Comma
            )
        })
        .count();
    table_count.saturating_mul(10) >= tokens.len().saturating_mul(7)
}

fn looks_like_data_preset(tokens: &[NormToken]) -> bool {
    if tokens.is_empty() {
        return false;
    }
    let has_container = tokens
        .iter()
        .any(|t| matches!(t, NormToken::StructLit | NormToken::ArrayLit));
    let has_logic_or_ops = tokens.iter().any(|t| {
        matches!(
            t,
            NormToken::If
                | NormToken::Else
                | NormToken::For
                | NormToken::While
                | NormToken::Loop
                | NormToken::Match
                | NormToken::Case
                | NormToken::Try
                | NormToken::Catch
                | NormToken::Throw
                | NormToken::Await
                | NormToken::Yield
                | NormToken::Let
                | NormToken::Assign
                | NormToken::Lambda
                | NormToken::Call
                | NormToken::BinAdd
                | NormToken::BinSub
                | NormToken::BinMul
                | NormToken::BinDiv
                | NormToken::BinMod
                | NormToken::BinEq
                | NormToken::BinNe
                | NormToken::BinOrd
                | NormToken::BinLogic
                | NormToken::BinBit
        )
    });
    has_container && !has_logic_or_ops
}

fn normalize_call_targets(raw_calls: &[String]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for raw in raw_calls {
        let last = raw
            .rsplit(['.', ':'])
            .next()
            .unwrap_or(raw)
            .trim()
            .to_ascii_lowercase();
        if last.len() < 2 {
            continue;
        }
        if GENERIC_STDLIB_CALLS.contains(&last.as_str()) {
            continue;
        }
        set.insert(last);
    }
    set.into_iter().collect()
}

pub fn split_identifier_words(raw: &str) -> Vec<String> {
    let mut words = BTreeSet::new();
    let mut buf = String::new();
    let chars: Vec<char> = raw.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if ch == '_' || ch == '-' || ch == '.' || ch == ':' || ch.is_whitespace() {
            flush_word(&mut buf, &mut words);
            continue;
        }
        let prev = idx.checked_sub(1).map(|i| chars[i]);
        let next = chars.get(idx + 1).copied();
        let boundary = ch.is_uppercase()
            && (prev.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit())
                || (prev.is_some_and(char::is_uppercase) && next.is_some_and(char::is_lowercase)));
        if boundary && !buf.is_empty() {
            flush_word(&mut buf, &mut words);
        }
        for lower in ch.to_lowercase() {
            buf.push(lower);
        }
    }
    flush_word(&mut buf, &mut words);
    words.into_iter().collect()
}

fn flush_word(buf: &mut String, out: &mut BTreeSet<String>) {
    if buf.chars().count() >= 2 {
        out.insert(std::mem::take(buf));
    } else {
        buf.clear();
    }
}

pub fn coarse_type_code(raw: &str) -> char {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "()" {
        return 'u';
    }
    let lower = trimmed.to_ascii_lowercase();
    let head = lower
        .split(['<', '[', '(', ' ', '?', '|', '&'])
        .next()
        .unwrap_or("")
        .rsplit(['.', ':'])
        .next()
        .unwrap_or("");
    if matches!(
        head,
        "str" | "string" | "char" | "path" | "pathbuf" | "osstr" | "osstring"
    ) {
        's'
    } else if matches!(
        head,
        "bool" | "boolean"
    ) {
        'b'
    } else if matches!(
        head,
        "i8" | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "f16"
            | "f32"
            | "f64"
            | "f128"
            | "int"
            | "long"
            | "short"
            | "byte"
            | "sbyte"
            | "uint"
            | "ulong"
            | "ushort"
            | "float"
            | "double"
            | "decimal"
            | "number"
            | "bigint"
    ) {
        'n'
    } else if matches!(
        head,
        "vec"
            | "vecdeque"
            | "slice"
            | "list"
            | "array"
            | "ienumerable"
            | "icollection"
            | "ilist"
            | "ireadonlylist"
            | "ireadonlycollection"
            | "set"
            | "btreeset"
            | "hashset"
            | "dict"
            | "map"
            | "btreemap"
            | "hashmap"
            | "dictionary"
            | "idictionary"
            | "record"
            | "tuple"
            | "sequence"
            | "iterable"
    ) || trimmed.starts_with('[')
        || trimmed.ends_with("[]")
    {
        'c'
    } else if matches!(head, "option" | "result" | "optional" | "nullable" | "task" | "promise") {
        'o'
    } else if matches!(head, "void" | "none" | "unit" | "never") {
        'u'
    } else {
        '_'
    }
}

pub fn format_fn_shape(param_codes: &[char], ret_code: char) -> String {
    let mut out = format!("{}:", param_codes.len());
    if !param_codes.is_empty() {
        for (idx, code) in param_codes.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push(*code);
        }
    }
    out.push_str("->");
    out.push(ret_code);
    out
}

pub fn normalize_allow_duplicate_pair_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((left, right)) = trimmed.split_once("<->") {
        if right.contains("<->") {
            return None;
        }
        let norm_left = normalize_dupe_endpoint(left)?;
        let norm_right = normalize_dupe_endpoint(right)?;
        let (a, b) = if norm_left <= norm_right {
            (norm_left, norm_right)
        } else {
            (norm_right, norm_left)
        };
        return Some(format!("{a} <-> {b}"));
    }
    normalize_dupe_endpoint(trimmed)
}

fn normalize_dupe_endpoint(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let (scope, fn_part) = trimmed.split_once("::")?;
    if scope.is_empty() || fn_part.is_empty() || fn_part.contains("::") {
        return None;
    }
    if fn_part.contains('/') || fn_part.contains('\\') {
        return None;
    }
    let parts: Vec<&str> = fn_part.split('.').collect();
    if parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let norm_scope = if scope.contains('/') || scope.contains('\\') || scope.contains('.') {
        if !is_safe_rel_path(scope) {
            return None;
        }
        normalize_rel_path(scope)
    } else {
        if !is_valid_id(scope) {
            return None;
        }
        scope.to_string()
    };
    Some(format!("{norm_scope}::{fn_part}"))
}

fn fnv1a_tokens(tokens: &[NormToken]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &tok in tokens {
        hash ^= tok as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
