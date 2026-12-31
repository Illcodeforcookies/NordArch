use super::agent_format_i18n::{labels_for, localize_finding_message, OutputLang};
use super::{apply_token_budget, join_capped, severity_label, to_pretty_json, FormatOptions};
use crate::analyzer::{
    ApiReport, ArchDiffReport, ContractUsageStatus, EdgeDetailReport, FlowReport,
    MatrixCellStatus, MatrixReport, RefKind, RefsReport,
};
use crate::schema::ContractKind;

pub fn format_flow(report: &FlowReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    if report.flows.is_empty() {
        let msg = if sv {
            "FLÖDEN: Inga flöden registrerade i docs/arch.json."
        } else {
            "FLOWS: No flows registered in docs/arch.json."
        };
        return apply_token_budget(&[msg.to_string()], opts.max_tokens, l.use_json_hint, l.more_word);
    }

    let mut lines = Vec::new();
    if report.filter.is_none() && report.flows.len() > 1 {
        let header = if sv {
            format!("FLÖDEN ({})", report.flows.len())
        } else {
            format!("FLOWS ({})", report.flows.len())
        };
        lines.push(header);
        for fl in &report.flows {
            let over = if fl.over_budget {
                if sv { " [ÖVER BUDGET]" } else { " [OVER BUDGET]" }
            } else {
                ""
            };
            lines.push(format!(
                "- {} ({}): {}/{} ms · {} · {} {}{over}",
                fl.id,
                fl.trigger,
                fl.steps_sum_ms,
                fl.budget_ms,
                fl.health.to_ascii_uppercase(),
                fl.steps.len(),
                if sv { "steg" } else { "steps" }
            ));
        }
        return apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word);
    }

    for fl in &report.flows {
        let status = if fl.over_budget {
            if sv { "ÖVER" } else { "OVER" }
        } else {
            "OK"
        };
        lines.push(format!(
            "{} {} ({}): {}/{} ms [{status} · {}] · {}",
            if sv { "FLÖDE" } else { "FLOW" },
            fl.id,
            fl.trigger,
            fl.steps_sum_ms,
            fl.budget_ms,
            fl.health.to_ascii_uppercase(),
            fl.name
        ));
        for s in &fl.steps {
            lines.push(format!(
                "  {}. {} [{}] {} ms ({}%): {}",
                s.index,
                s.block,
                s.health.to_ascii_uppercase(),
                s.budget_ms,
                s.share_pct,
                s.action
            ));
        }
    }
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_matrix(report: &MatrixReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    if report.matrices.is_empty() {
        let msg = if sv {
            "MATRIS: Inga matchande kantfallsmatriser."
        } else {
            "MATRIX: No matching edge-case matrices."
        };
        return apply_token_budget(&[msg.to_string()], opts.max_tokens, l.use_json_hint, l.more_word);
    }

    let mut lines = vec![format!(
        "{}: {} {} · {} {} · {} {}",
        if sv { "MATRISER" } else { "MATRICES" },
        report.total_green,
        if sv { "gröna" } else { "green" },
        report.total_yellow,
        l.yellow_word,
        report.total_red,
        l.red_word
    )];

    for m in &report.matrices {
        lines.push(format!(
            "{} ({}): G={} Y={} R={}",
            m.id, m.name, m.green_count, m.yellow_count, m.red_count
        ));
        for c in &m.cells {
            let sev = match c.status {
                MatrixCellStatus::Green => "GREEN",
                MatrixCellStatus::Yellow => "YELLOW",
                MatrixCellStatus::Red => "RED",
            };
            let detail = match (&c.owner, &c.expect) {
                (Some(owner), Some(exp)) => {
                    let test_part = c.test.as_deref().unwrap_or(if sv { "saknar test" } else { "no test" });
                    format!("{owner}: {exp} ({test_part})")
                }
                _ => if sv { "tom lucka".to_string() } else { "empty gap".to_string() },
            };
            lines.push(format!(
                "  {sev} [{}] {} / {}: {detail}",
                c.cell, c.row, c.col
            ));
        }
    }
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_diff(report: &ArchDiffReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    let mut lines = vec![format!(
        "DIFF vs {}: {}={} ({:+}) · +R={} +Y={}",
        report.base_ref,
        l.files_word,
        report.current_file_count,
        report.file_delta,
        report.red_delta,
        report.yellow_delta
    )];

    if !report.blocks_added.is_empty() {
        lines.push(format!(
            "+{}: {}",
            if sv { "Klossar" } else { "Blocks" },
            join_capped(&report.blocks_added, 8, ",")
        ));
    }
    if !report.blocks_removed.is_empty() {
        let removed: Vec<String> = report.blocks_removed.iter().map(|b| b.id.clone()).collect();
        lines.push(format!(
            "-{}: {}",
            if sv { "Klossar" } else { "Blocks" },
            join_capped(&removed, 8, ",")
        ));
    }
    if !report.blocks_changed.is_empty() {
        let changed: Vec<String> = report
            .blocks_changed
            .iter()
            .map(|b| format!("{}({:+})", b.id, b.line_delta))
            .collect();
        lines.push(format!(
            "~{}: {}",
            if sv { "Ändrade" } else { "Changed" },
            join_capped(&changed, 8, ",")
        ));
    }
    for e in &report.edges_added {
        let viol = if e.has_violation { " [!]" } else { "" };
        lines.push(format!("+EDGE: {} -> {}{viol}", e.from, e.to));
    }
    for e in &report.edges_removed {
        lines.push(format!("-EDGE: {} -> {}", e.from, e.to));
    }
    for f in &report.findings_added {
        let sev = severity_label(f.severity);
        let target = f.path.as_deref().or(f.block_id.as_deref()).unwrap_or("-");
        let msg = localize_finding_message(&f.rule, &f.message, opts.lang);
        lines.push(format!("+FINDING {sev} [{}] {target}: {msg}", f.rule));
    }
    for f in &report.findings_resolved {
        let sev = severity_label(f.severity);
        let target = f.path.as_deref().or(f.block_id.as_deref()).unwrap_or("-");
        lines.push(format!("-RESOLVED {sev} [{}] {target}", f.rule));
    }
    let ratchet_tag = if sv { "SPÄRRHJUL" } else { "RATCHET" };
    for r in &report.canonical_regressions {
        let lines_str = if r.new_lines.is_empty() {
            String::new()
        } else {
            format!(
                " L{}",
                r.new_lines
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        lines.push(format!(
            "+{ratchet_tag} [{}] {} (+{}: {}->{}{lines_str}) -> {}",
            r.canonical_id,
            r.path,
            r.delta,
            r.base_count,
            r.current_count,
            r.owner_paths.join(", ")
        ));
    }
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_api(report: &ApiReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    let mut meta = Vec::new();
    if let Some(bid) = &report.block_id {
        meta.push(format!("{}={bid}", if sv { "kloss" } else { "block" }));
    }
    if let Some(zid) = &report.zone_id {
        meta.push(format!("{}={zid}", if sv { "zon" } else { "zone" }));
    }
    meta.push(format!(
        "{} {}",
        report.contract_count,
        if sv { "kontrakt" } else { "contracts" }
    ));
    meta.push(format!(
        "{} {}",
        report.member_count,
        if sv { "medlemmar" } else { "members" }
    ));
    if report.possibly_unused_count > 0 {
        meta.push(format!(
            "{} {}",
            report.possibly_unused_count,
            if sv { "troligen oanvända" } else { "possibly unused" }
        ));
    }
    let mut lines = vec![format!("API {} ({})", report.target, meta.join(" · "))];

    for f in &report.files {
        if f.contracts.is_empty() && report.contract_count > 0 {
            continue;
        }
        let file_tag = if sv { "FIL" } else { "FILE" };
        let facade_tag = if f.is_facade {
            if sv { " [fasad]" } else { " [facade]" }
        } else {
            ""
        };
        lines.push(format!("{file_tag} {}{facade_tag}", f.path));
        for c in &f.contracts {
            let kind = contract_kind_label(c.kind);
            let doc_part = c
                .doc
                .as_deref()
                .map(|d| format!(" — {d}"))
                .unwrap_or_default();
            let usage_tag = f
                .usages
                .iter()
                .find(|u| u.name == c.name && u.line == c.line)
                .map(|u| {
                    if u.ref_count > 0 {
                        format!(" (refs: {})", u.ref_count)
                    } else if u.status == ContractUsageStatus::PossiblyUnused {
                        if sv {
                            " [tips: troligen oanvänd]".to_string()
                        } else {
                            " [hint: possibly unused]".to_string()
                        }
                    } else {
                        String::new()
                    }
                })
                .unwrap_or_default();
            lines.push(format!(
                "  L{} [{kind}] {}{doc_part}{usage_tag}",
                c.line, c.signature
            ));
            for m in &c.members {
                let mkind = contract_kind_label(m.kind);
                lines.push(format!("    L{} [{mkind}] {}", m.line, m.signature));
            }
        }
    }
    if report.contract_count == 0 {
        lines.push(if sv {
            "Inga publika kontrakt hittades.".to_string()
        } else {
            "No public contracts found.".to_string()
        });
    }
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_refs(report: &RefsReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    let mut lines = vec![format!(
        "REFS {} ({} {} · {} {})",
        report.query,
        report.definitions.len(),
        if sv { "def" } else { "defs" },
        report.total_references,
        if sv { "ref" } else { "refs" }
    )];
    if !report.caller_blocks.is_empty() {
        lines.push(format!(
            "{}: {}",
            if sv { "ANROPANDE KLOSSAR" } else { "CALLER BLOCKS" },
            join_capped(&report.caller_blocks, 8, ", ")
        ));
    }
    for d in &report.definitions {
        let blk = d.block_id.as_deref().unwrap_or("-");
        lines.push(format!(
            "DEF [{blk}] {}:{} [{}] {}",
            d.path, d.line, d.kind, d.signature
        ));
    }
    for r in &report.references {
        let blk = r.block_id.as_deref().unwrap_or("-");
        let kind = match r.ref_kind {
            RefKind::Import => "import",
            RefKind::Reexport => "reexport",
            RefKind::Usage => "usage",
            RefKind::Axaml => "axaml",
        };
        let via = if r.via_reexport.is_empty() {
            String::new()
        } else {
            format!(" (via {})", r.via_reexport.join(" -> "))
        };
        lines.push(format!("REF [{blk}] {} [{kind}]{via}", r.path));
    }
    if report.definitions.is_empty() && report.references.is_empty() {
        lines.push(if sv {
            "Inga definitioner eller referenser hittades.".to_string()
        } else {
            "No definitions or references found.".to_string()
        });
    }
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_edge_detail(report: &EdgeDetailReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    let mut tags = Vec::new();
    if report.has_violation {
        tags.push(if sv { "[BROTT]" } else { "[VIOLATION]" });
    }
    if report.in_cycle {
        tags.push(if sv { "[CIRKEL]" } else { "[CYCLE]" });
    }
    if report.redundant {
        tags.push(if sv { "[OMVÄG]" } else { "[REDUNDANT]" });
    }
    let tag_suffix = if tags.is_empty() {
        String::new()
    } else {
        format!(" {}", tags.join(" "))
    };
    let head = if sv {
        format!(
            "KOPPLING {} -> {} | filer={} symboler={}{tag_suffix}",
            report.from_block, report.to_block, report.file_link_count, report.symbol_count
        )
    } else {
        format!(
            "WHY {} -> {} | files={} symbols={}{tag_suffix}",
            report.from_block, report.to_block, report.file_link_count, report.symbol_count
        )
    };
    let mut lines = vec![head];
    if !report.exists {
        lines.push(if sv {
            format!(
                "Ingen direkt kodkoppling hittades mellan '{}' och '{}'.",
                report.from_block, report.to_block
            )
        } else {
            format!(
                "No direct code edge found between '{}' and '{}'.",
                report.from_block, report.to_block
            )
        });
        return apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word);
    }
    for link in &report.links {
        let sym_str = if link.symbols.is_empty() {
            String::new()
        } else {
            let formatted: Vec<String> = link
                .symbols
                .iter()
                .map(|s| match s.to_line {
                    Some(ln) => format!("{}:L{ln}", s.name),
                    None => s.name.clone(),
                })
                .collect();
            format!(" ({})", join_capped(&formatted, 5, ", "))
        };
        let via = if link.via_reexport.is_empty() {
            String::new()
        } else {
            format!(" [via {}]", link.via_reexport.join(" -> "))
        };
        let rules = if link.violations.is_empty() {
            String::new()
        } else {
            format!(" [{}]", link.violations.join(","))
        };
        lines.push(format!(
            "- {} -> {}{sym_str}{via}{rules}",
            link.from_file, link.to_file
        ));
    }
    for reason in &report.violation_reasons {
        lines.push(format!("! {reason}"));
    }
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

fn contract_kind_label(kind: ContractKind) -> &'static str {
    match kind {
        ContractKind::Function => "fn",
        ContractKind::Class => "class",
        ContractKind::Struct => "struct",
        ContractKind::Enum => "enum",
        ContractKind::Interface => "interface",
        ContractKind::Trait => "trait",
        ContractKind::Record => "record",
        ContractKind::Type => "type",
        ContractKind::Const => "const",
        ContractKind::Method => "method",
        ContractKind::Property => "prop",
        ContractKind::Field => "field",
        ContractKind::Table => "table",
        ContractKind::View => "view",
        ContractKind::Trigger => "trigger",
        ContractKind::Index => "index",
    }
}
