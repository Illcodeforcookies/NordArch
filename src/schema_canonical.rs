use super::schema_types::{
    is_safe_rel_path, is_valid_id, normalize_rel_path, CanonicalBlockSpec, ForbidPatternSpec,
    SchemaError,
};
use serde_json;
use std::collections::BTreeSet;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

pub(super) fn validate_canonical_blocks(
    items: &[CanonicalBlockSpec],
    block_ids: Option<&BTreeSet<String>>,
) -> Result<(), SchemaError> {
    let mut seen_ids = BTreeSet::new();
    for cb in items {
        let id = cb.id.trim();
        if !is_valid_id(id) {
            return Err(SchemaError::new(format!(
                "Ogiltigt canonical_blocks-id '{id}': använd bara bokstäver, siffror, '_' eller '-'."
            )));
        }
        if !seen_ids.insert(id.to_string()) {
            return Err(SchemaError::new(format!(
                "Duplicerat canonical_blocks-id: '{id}'."
            )));
        }
        if cb.summary.trim().is_empty() {
            return Err(SchemaError::new(format!(
                "canonical_blocks '{id}' saknar summary."
            )));
        }
        if let Some(bid) = &cb.block {
            let trimmed = bid.trim();
            if !is_valid_id(trimmed) {
                return Err(SchemaError::new(format!(
                    "canonical_blocks '{id}' har ogiltigt block-id '{bid}'."
                )));
            }
            if let Some(valid_ids) = block_ids {
                if !valid_ids.contains(trimmed) {
                    return Err(SchemaError::new(format!(
                        "canonical_blocks '{id}' pekar på okänd byggkloss '{trimmed}'."
                    )));
                }
            }
        }
        if cb.owner_paths.is_empty() {
            return Err(SchemaError::new(format!(
                "canonical_blocks '{id}' måste ha minst en sökväg i owner_paths."
            )));
        }
        for p in &cb.owner_paths {
            validate_canonical_glob(id, "owner_paths", p)?;
        }
        for p in &cb.allow_paths {
            validate_canonical_glob(id, "allow_paths", p)?;
        }
        for sym in &cb.owner_symbols {
            let trimmed = sym.trim();
            if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
                return Err(SchemaError::new(format!(
                    "canonical_blocks '{id}' har ogiltig symbolpost '{sym}' i owner_symbols."
                )));
            }
        }
        for (idx, pat) in cb.forbid_patterns.iter().enumerate() {
            let rx = pat.regex.trim();
            if rx.is_empty() {
                return Err(SchemaError::new(format!(
                    "canonical_blocks '{id}' forbid_patterns[{idx}] får inte ha tom regex."
                )));
            }
            regex_automata::meta::Regex::new(rx).map_err(|e| {
                SchemaError::new(format!(
                    "canonical_blocks '{id}' forbid_patterns[{idx}] har ogiltig regex '{rx}': {e}"
                ))
            })?;
        }
    }
    Ok(())
}

fn validate_canonical_glob(id: &str, field: &str, raw: &str) -> Result<(), SchemaError> {
    let norm = normalize_rel_path(raw);
    if !is_safe_rel_path(raw) || norm == "." || norm == "**" {
        return Err(SchemaError::new(format!(
            "canonical_blocks '{id}' har ogiltig sökväg '{raw}' i {field}."
        )));
    }
    globset::GlobBuilder::new(&norm)
        .literal_separator(true)
        .build()
        .map_err(|e| {
            SchemaError::new(format!(
                "canonical_blocks '{id}' har ogiltigt globmönster '{raw}' i {field}: {e}"
            ))
        })?;
    Ok(())
}

pub(super) fn normalize_canonical_blocks(items: &[CanonicalBlockSpec]) -> Vec<CanonicalBlockSpec> {
    let mut out: Vec<CanonicalBlockSpec> = items
        .iter()
        .map(|cb| {
            let mut owner_paths: Vec<String> = cb
                .owner_paths
                .iter()
                .map(|p| normalize_rel_path(p))
                .collect();
            owner_paths.sort();
            owner_paths.dedup();

            let mut allow_paths: Vec<String> = cb
                .allow_paths
                .iter()
                .map(|p| normalize_rel_path(p))
                .collect();
            allow_paths.sort();
            allow_paths.dedup();

            let mut owner_symbols: Vec<String> = cb
                .owner_symbols
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            owner_symbols.sort();
            owner_symbols.dedup();

            let mut forbid_patterns: Vec<ForbidPatternSpec> = cb
                .forbid_patterns
                .iter()
                .map(|p| ForbidPatternSpec {
                    regex: p.regex.trim().to_string(),
                    strip_comments: p.strip_comments,
                    strip_strings: p.strip_strings,
                })
                .collect();
            forbid_patterns.sort();
            forbid_patterns.dedup();

            CanonicalBlockSpec {
                id: cb.id.trim().to_string(),
                summary: cb.summary.trim().to_string(),
                block: cb
                    .block
                    .as_ref()
                    .map(|b| b.trim().to_string())
                    .filter(|b| !b.is_empty()),
                owner_paths,
                owner_symbols,
                allow_paths,
                forbid_patterns,
                severity: cb.severity,
                message: cb.message.trim().to_string(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}

pub fn canonical_rules_hash(items: &[CanonicalBlockSpec]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let normalized = normalize_canonical_blocks(items);
    let json = serde_json::to_string(&normalized).unwrap_or_default();
    fnv1a_64_hex(json.as_bytes())
}
