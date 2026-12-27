use super::agent_format_i18n::{labels_for, OutputLang};
use crate::analyzer::{DataflowReport, SplitReport, WhatIfReport};

pub(super) fn whatif_lines(report: &WhatIfReport, lang: OutputLang) -> (Vec<String>, &'static str, &'static str) {
    let l = labels_for(lang);
    let sv = lang == OutputLang::Sv;
    let status = if report.ok { l.ok } else { l.fail };
    let mut lines = vec![format!(
        "{} {status} · ΔR {:+} · ΔY {:+} · {} {}",
        if sv { "TÄNK OM" } else { "WHATIF" },
        report.delta_red,
        report.delta_yellow,
        report.new_cycles.len(),
        if sv { "nya cirklar" } else { "new cycles" }
    )];
    lines.push(report.summary.clone());
    if !report.affected_blocks.is_empty() {
        lines.push(format!(
            "{}: {}",
            if sv { "PÅVERKADE KLOSSAR" } else { "AFFECTED BLOCKS" },
            cap_list(&report.affected_blocks, 8)
        ));
    }
    if !report.affected_tests.is_empty() {
        lines.push(format!(
            "{}: {}",
            if sv { "PÅVERKADE TESTER" } else { "AFFECTED TESTS" },
            cap_list(&report.affected_tests, 6)
        ));
    }
    for cyc in &report.new_cycles {
        lines.push(format!("{}: {cyc}", if sv { "NY CIRKEL" } else { "NEW CYCLE" }));
    }
    for f in &report.new_findings {
        lines.push(format!("+ {f}"));
    }
    for f in &report.resolved_findings {
        lines.push(format!("- {f}"));
    }
    (lines, l.use_json_hint, l.more_word)
}

pub(super) fn split_lines(report: &SplitReport, lang: OutputLang) -> (Vec<String>, &'static str, &'static str) {
    let l = labels_for(lang);
    let sv = lang == OutputLang::Sv;
    if !report.can_split {
        let reason = report.reason.as_deref().unwrap_or("-");
        let msg = if sv {
            format!("KLYV {} ({} filer): ej möjlig — {reason}", report.block_id, report.file_count)
        } else {
            format!("SPLIT {} ({} files): not possible — {reason}", report.block_id, report.file_count)
        };
        return (vec![msg], l.use_json_hint, l.more_word);
    }
    let mut lines = vec![if sv {
        format!(
            "KLYV {} ({} filer -> {} grupper · snitt {}/{} kanter)",
            report.block_id,
            report.file_count,
            report.groups.len(),
            report.cut_edges,
            report.total_internal_edges
        )
    } else {
        format!(
            "SPLIT {} ({} files -> {} groups · cut {}/{} edges)",
            report.block_id,
            report.file_count,
            report.groups.len(),
            report.cut_edges,
            report.total_internal_edges
        )
    }];
    for g in &report.groups {
        lines.push(format!(
            "- {} ({}) [in={} out={}]: {}",
            g.id,
            g.suggested_name,
            g.internal_edges,
            g.external_edges,
            cap_list(&g.files, 5)
        ));
    }
    (lines, l.use_json_hint, l.more_word)
}

pub(super) fn dataflow_lines(report: &DataflowReport, lang: OutputLang) -> (Vec<String>, &'static str, &'static str) {
    let l = labels_for(lang);
    let sv = lang == OutputLang::Sv;
    let multi_count = report.tables.iter().filter(|t| t.multi_writer).count();
    let missing_bindings = report
        .axaml_bindings
        .iter()
        .filter(|b| b.status == "missing")
        .count();
    let mut lines = vec![if sv {
        format!(
            "DATAFLÖDE: {} tabeller ({} multi-writer) · {} .axaml-bindningar ({} saknas)",
            report.tables.len(),
            multi_count,
            report.axaml_bindings.len(),
            missing_bindings
        )
    } else {
        format!(
            "DATAFLOW: {} tables ({} multi-writer) · {} .axaml bindings ({} missing)",
            report.tables.len(),
            multi_count,
            report.axaml_bindings.len(),
            missing_bindings
        )
    }];
    for t in &report.tables {
        let flag = if t.multi_writer {
            if sv { " [FLERA SKRIVARE]" } else { " [MULTI-WRITER]" }
        } else {
            ""
        };
        let writers = if t.writers.is_empty() { "-".to_string() } else { t.writers.join(",") };
        let readers = if t.readers.is_empty() { "-".to_string() } else { t.readers.join(",") };
        lines.push(format!("- SQL {}: W=[{writers}] R=[{readers}]{flag}", t.table));
    }
    for b in &report.axaml_bindings {
        if b.status == "ok" {
            continue;
        }
        lines.push(format!(
            "- AXAML [{}] {}: {} -> {}",
            b.status.to_ascii_uppercase(),
            b.file,
            b.data_type,
            b.property
        ));
    }
    (lines, l.use_json_hint, l.more_word)
}

fn cap_list(items: &[String], limit: usize) -> String {
    if items.len() <= limit {
        return items.join(", ");
    }
    let shown: Vec<&str> = items.iter().take(limit).map(String::as_str).collect();
    format!("{}, (+{})", shown.join(", "), items.len() - limit)
}
