use crate::schema::{ArchSpec, BlockSpec, ObservedFile, ZoneSpec};
use std::collections::BTreeMap;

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
