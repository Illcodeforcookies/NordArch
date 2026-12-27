use super::analyzer_types::FileEdge;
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

pub(super) fn check_edge_rules(
    spec: &ArchSpec,
    file_edges: &[FileEdge],
    file_map: &BTreeMap<&str, &ObservedFile>,
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    block_map: &BTreeMap<&str, &BlockSpec>,
    findings: &mut BTreeSet<CheckFinding>,
) {
    for edge in file_edges {
        let Some(to_file) = file_map.get(edge.to.as_str()) else {
            continue;
        };
        let Some(to_bid) = to_file.block_id.as_deref() else {
            continue;
        };
        let Some(to_block) = block_map.get(to_bid) else {
            continue;
        };
        let from_bid = file_map
            .get(edge.from.as_str())
            .and_then(|f| f.block_id.as_deref());
        let via_suffix = if edge.via_reexport.is_empty() {
            String::new()
        } else {
            format!(" (via {})", edge.via_reexport.join(" -> "))
        };

        if let Some(fb_id) = from_bid {
            if fb_id == to_bid {
                continue;
            }
            if let Some(from_block) = block_map.get(fb_id) {
                if let Some(v) = check_zone_dep(zone_map, from_block, to_block) {
                    findings.insert(CheckFinding {
                        severity: Severity::Red,
                        rule: v.rule.to_string(),
                        message: format!(
                            "{}[{}] -> {}[{}] ej tillåten ({} -> {}){}",
                            from_block.id,
                            from_block.zone,
                            to_block.id,
                            to_block.zone,
                            edge.from,
                            edge.to,
                            via_suffix
                        ),
                        path: Some(edge.from.clone()),
                        block_id: Some(from_block.id.clone()),
                    });
                }

                for v in check_forbid_tag_deps(spec, from_block, to_block) {
                    findings.insert(CheckFinding {
                        severity: Severity::Red,
                        rule: v.rule.to_string(),
                        message: format!(
                            "{} -> {} förbjuden: {} ({} -> {}){}",
                            from_block.id,
                            to_block.id,
                            v.detail,
                            edge.from,
                            edge.to,
                            via_suffix
                        ),
                        path: Some(edge.from.clone()),
                        block_id: Some(from_block.id.clone()),
                    });
                }
            }
        }

        // Fasadkontroll: första hoppet som går in i `to_block` måste vara klossens deklarerade `facade`.
        let entry_in_to_block = entry_file_in_block(
            &edge.via_reexport,
            &edge.to,
            file_map,
            to_bid,
        );

        if let Some(v) = check_facade_bypass(from_bid, to_block, entry_in_to_block) {
            findings.insert(CheckFinding {
                severity: Severity::Red,
                rule: v.rule.to_string(),
                message: format!(
                    "{} kringgår fasaden i '{}': {}{}",
                    edge.from, to_block.id, v.detail, via_suffix
                ),
                path: Some(edge.from.clone()),
                block_id: from_bid.map(str::to_string),
            });
        }
    }
}

pub(super) fn check_sql_rules(
    spec: &ArchSpec,
    files: &[ObservedFile],
    block_map: &BTreeMap<&str, &BlockSpec>,
    findings: &mut BTreeSet<CheckFinding>,
) {
    for f in files {
        let mut db_uses: Vec<&str> = Vec::new();
        for imp in &f.imports {
            if let Some(rest) = imp.strip_prefix("sql_unsafe::") {
                let (line_str, kind) = rest.split_once(':').unwrap_or((rest, "concat"));
                let msg = match kind {
                    "interp" => format!("Interpolerad sträng ($\"...\") i SQL-fråga på rad {line_str}: använd parametriserad SQL (@param / $1) i stället."),
                    "format" => format!("string.Format(...) i SQL-fråga på rad {line_str}: använd parametriserad SQL (@param / $1) i stället."),
                    _ => format!("Dynamisk strängsammanslagning (+) i SQL-fråga på rad {line_str}: använd parametriserad SQL (@param / $1) i stället."),
                };
                findings.insert(CheckFinding {
                    severity: Severity::Red,
                    rule: "unsafe_sql".to_string(),
                    message: msg,
                    path: Some(f.path.clone()),
                    block_id: f.block_id.clone(),
                });
            } else if let Some(driver) = imp.strip_prefix("sql_db_use::") {
                db_uses.push(driver);
            }
        }
        if db_uses.is_empty() || f.language.as_deref() == Some("sql") || f.path.to_ascii_lowercase().ends_with(".sql") {
            continue;
        }
        let block = f.block_id.as_deref().and_then(|bid| block_map.get(bid));
        let allowed = if !spec.rules.sql_allowed_tags.is_empty() {
            block.is_some_and(|b| b.tags.iter().any(|t| spec.rules.sql_allowed_tags.iter().any(|ok| ok == t)))
        } else {
            !block.is_some_and(|b| b.tags.iter().any(|t| t == "pure" || t == "ui"))
        };
        if !allowed {
            let reason = if !spec.rules.sql_allowed_tags.is_empty() {
                format!("utanför tillåtet lagringslager (tillåtna taggar: {})", spec.rules.sql_allowed_tags.join(", "))
            } else {
                "ej tillåten i 'pure'/'ui'-kloss".to_string()
            };
            findings.insert(CheckFinding {
                severity: Severity::Red,
                rule: "sql_boundary".to_string(),
                message: format!("Databas/SQL-kod ({}) i {}: {reason}", db_uses.join(", "), f.path),
                path: Some(f.path.clone()),
                block_id: f.block_id.clone(),
            });
        }
    }
}

pub(super) fn check_pure_state_rules(
    spec: &ArchSpec,
    files: &[ObservedFile],
    block_map: &BTreeMap<&str, &BlockSpec>,
    strict: bool,
    findings: &mut BTreeSet<CheckFinding>,
) {
    if !spec.rules.forbid_pure_implicit_state {
        return;
    }
    for f in files {
        if f.state_signals.is_empty() {
            continue;
        }
        let is_pure = f
            .block_id
            .as_deref()
            .and_then(|bid| block_map.get(bid))
            .is_some_and(|b| b.tags.iter().any(|t| t == "pure"));
        if !is_pure {
            continue;
        }
        for sig in &f.state_signals {
            match sig.kind {
                crate::schema::StateSignalKind::GlobalMutable
                | crate::schema::StateSignalKind::GlobalShared => {
                    let detail = if sig.detail.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", sig.detail)
                    };
                    findings.insert(CheckFinding {
                        severity: Severity::Red,
                        rule: "pure_global_state".to_string(),
                        message: format!(
                            "Dolt globalt/delat tillstånd '{}'{} på rad {} i ren kloss ('pure'): {}",
                            sig.name, detail, sig.line, f.path
                        ),
                        path: Some(f.path.clone()),
                        block_id: f.block_id.clone(),
                    });
                }
                crate::schema::StateSignalKind::EnvClockRandom => {
                    let sev = if strict { Severity::Red } else { Severity::Yellow };
                    findings.insert(CheckFinding {
                        severity: sev,
                        rule: "pure_env_state".to_string(),
                        message: format!(
                            "Dold klocka/slump/miljö '{}' på rad {} i ren kloss ('pure'): {}",
                            sig.name, sig.line, f.path
                        ),
                        path: Some(f.path.clone()),
                        block_id: f.block_id.clone(),
                    });
                }
                crate::schema::StateSignalKind::FlagCluster => {}
            }
        }
    }
}
