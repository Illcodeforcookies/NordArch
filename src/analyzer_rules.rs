use crate::schema::{ArchSpec, BlockSpec, BlockStatus, CheckFinding, ObservedFile, Severity, ZoneSpec};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RuleViolation {
    pub(super) rule: &'static str,
    pub(super) detail: String,
}

pub(super) fn check_zone_dep(
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    from_block: &BlockSpec,
    to_block: &BlockSpec,
) -> Option<RuleViolation> {
    if from_block.zone == to_block.zone {
        return None;
    }
    let from_zone = zone_map.get(from_block.zone.as_str())?;
    if from_zone.allowed_deps.iter().any(|d| d == &to_block.zone) {
        return None;
    }
    Some(RuleViolation {
        rule: "zone_dep",
        detail: format!("{} -> {} ej tillåten", from_block.zone, to_block.zone),
    })
}

pub(super) fn check_forbid_tag_deps(
    spec: &ArchSpec,
    from_block: &BlockSpec,
    to_block: &BlockSpec,
) -> Vec<RuleViolation> {
    let mut violations = Vec::new();
    for rule in &spec.rules.forbid_tag_deps {
        if !from_block.tags.iter().any(|t| t == &rule.from_tag) {
            continue;
        }
        for to_tag in &rule.to_tags {
            if to_block.tags.iter().any(|t| t == to_tag) {
                let mut detail = format!("{} -> {}", rule.from_tag, to_tag);
                if !rule.reason.is_empty() {
                    detail.push_str(&format!(" ({})", rule.reason));
                }
                violations.push(RuleViolation {
                    rule: "forbid_tag_dep",
                    detail,
                });
            }
        }
    }
    violations
}

pub(super) fn entry_file_in_block<'a>(
    via_reexport: &'a [String],
    fallback_to: &'a str,
    file_map: &BTreeMap<&str, &ObservedFile>,
    to_block_id: &str,
) -> &'a str {
    via_reexport
        .iter()
        .find(|mid| {
            file_map
                .get(mid.as_str())
                .and_then(|f| f.block_id.as_deref())
                == Some(to_block_id)
        })
        .map(String::as_str)
        .unwrap_or(fallback_to)
}

pub(super) fn check_facade_bypass(
    from_block_id: Option<&str>,
    to_block: &BlockSpec,
    entry_file_in_to_block: &str,
) -> Option<RuleViolation> {
    if from_block_id == Some(to_block.id.as_str()) {
        return None;
    }
    let facade = to_block.facade.as_deref()?;
    if entry_file_in_to_block == facade {
        return None;
    }
    Some(RuleViolation {
        rule: "facade_bypass",
        detail: format!(
            "Importera fasaden '{}' i stället för '{}'",
            facade, entry_file_in_to_block
        ),
    })
}

pub(super) fn check_missing_symbols(
    spec: &ArchSpec,
    files: &[ObservedFile],
    strict: bool,
    findings: &mut BTreeSet<CheckFinding>,
) {
    let mut symbols_per_block: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for f in files {
        let Some(bid) = f.block_id.as_deref() else {
            continue;
        };
        let set = symbols_per_block.entry(bid).or_default();
        for sym in &f.symbols {
            set.insert(sym.as_str());
        }
        for reexp in &f.reexports {
            if let Some(name) = super::analyzer_resolve::reexport_exported_name(reexp) {
                set.insert(name);
            }
        }
    }

    let sev = if strict { Severity::Red } else { Severity::Yellow };
    for block in &spec.blocks {
        if block.status != BlockStatus::Active || block.symbols.is_empty() {
            continue;
        }
        let found = symbols_per_block.get(block.id.as_str());
        for sym in &block.symbols {
            let exists = found.is_some_and(|s| s.contains(sym.as_str()));
            if !exists {
                findings.insert(CheckFinding {
                    severity: sev,
                    rule: "missing_symbol".to_string(),
                    message: format!("Officiell symbol '{}' saknas i klossen '{}'", sym, block.id),
                    path: block.facade.clone(),
                    block_id: Some(block.id.clone()),
                });
            }
        }
    }
}
