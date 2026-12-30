use super::agent_format_i18n::{labels_for, OutputLang};
use crate::analyzer::{DataflowReport, SplitReport, WhatIfOp, WhatIfReport};
use crate::schema::{tr, Lang};

pub(super) fn whatif_lines(
    report: &WhatIfReport,
    lang: OutputLang,
) -> (Vec<String>, &'static str, &'static str) {
    let l = labels_for(lang);
    let tr_lang: Lang = lang.into();
    let status = if report.ok { l.ok } else { l.fail };
    let dr = format!("{:+}", report.delta_red);
    let dy = format!("{:+}", report.delta_yellow);
    let cyc_len = report.new_cycles.len().to_string();
    let mut lines = vec![format!(
        "{} {status} · ΔR {dr} · ΔY {dy} · {cyc_len} {}",
        tr(tr_lang, "cli.whatif.tag", &[]),
        tr(tr_lang, "cli.whatif.new_cycles_word", &[])
    )];
    let summary = match &report.op {
        Some(WhatIfOp::MoveBlock { block, to_zone }) => {
            let from_zone = report.from_zone.as_deref().unwrap_or("?");
            let op_desc = tr(
                tr_lang,
                "whatif.op_move_desc",
                &[
                    ("block", block),
                    ("from_zone", from_zone),
                    ("to_zone", to_zone),
                ],
            );
            tr(
                tr_lang,
                "whatif.summary",
                &[
                    ("op", &op_desc),
                    ("delta_red", &dr),
                    ("delta_yellow", &dy),
                    ("cycles", &cyc_len),
                ],
            )
        }
        Some(WhatIfOp::AddEdge { from, to }) => {
            let op_desc = tr(tr_lang, "whatif.op_edge_desc", &[("from", from), ("to", to)]);
            tr(
                tr_lang,
                "whatif.summary",
                &[
                    ("op", &op_desc),
                    ("delta_red", &dr),
                    ("delta_yellow", &dy),
                    ("cycles", &cyc_len),
                ],
            )
        }
        None => report.summary.clone(),
    };
    lines.push(summary);
    if !report.affected_blocks.is_empty() {
        lines.push(format!(
            "{}: {}",
            tr(tr_lang, "cli.whatif.affected_blocks", &[]),
            cap_list(&report.affected_blocks, 8)
        ));
    }
    if !report.affected_tests.is_empty() {
        lines.push(format!(
            "{}: {}",
            tr(tr_lang, "cli.whatif.affected_tests", &[]),
            cap_list(&report.affected_tests, 6)
        ));
    }
    for cyc in &report.new_cycles {
        lines.push(format!("{}: {cyc}", tr(tr_lang, "cli.whatif.new_cycle", &[])));
    }
    for f in &report.new_findings {
        lines.push(format!("+ {f}"));
    }
    for f in &report.resolved_findings {
        lines.push(format!("- {f}"));
    }
    (lines, l.use_json_hint, l.more_word)
}

pub(super) fn split_lines(
    report: &SplitReport,
    lang: OutputLang,
) -> (Vec<String>, &'static str, &'static str) {
    let l = labels_for(lang);
    let tr_lang: Lang = lang.into();
    let files_str = report.file_count.to_string();
    if !report.can_split {
        let reason = if let Some(key) = &report.reason_key {
            let pairs: Vec<(&str, &str)> = report
                .reason_args
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            tr(tr_lang, key, &pairs)
        } else {
            report.reason.clone().unwrap_or_else(|| "-".to_string())
        };
        let msg = tr(
            tr_lang,
            "cli.split.cannot",
            &[
                ("block", &report.block_id),
                ("files", &files_str),
                ("reason", &reason),
            ],
        );
        return (vec![msg], l.use_json_hint, l.more_word);
    }
    let groups_str = report.groups.len().to_string();
    let cut_str = report.cut_edges.to_string();
    let total_str = report.total_internal_edges.to_string();
    let mut lines = vec![tr(
        tr_lang,
        "cli.split.header",
        &[
            ("block", &report.block_id),
            ("files", &files_str),
            ("groups", &groups_str),
            ("cut", &cut_str),
            ("total", &total_str),
        ],
    )];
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

pub(super) fn dataflow_lines(
    report: &DataflowReport,
    lang: OutputLang,
) -> (Vec<String>, &'static str, &'static str) {
    let l = labels_for(lang);
    let tr_lang: Lang = lang.into();
    let multi_count = report.tables.iter().filter(|t| t.multi_writer).count();
    let missing_bindings = report
        .axaml_bindings
        .iter()
        .filter(|b| b.status == "missing")
        .count();
    let tables_str = report.tables.len().to_string();
    let multi_str = multi_count.to_string();
    let bindings_str = report.axaml_bindings.len().to_string();
    let missing_str = missing_bindings.to_string();
    let mut lines = vec![tr(
        tr_lang,
        "cli.dataflow.header",
        &[
            ("tables", &tables_str),
            ("multi", &multi_str),
            ("bindings", &bindings_str),
            ("missing", &missing_str),
        ],
    )];
    for t in &report.tables {
        let flag = if t.multi_writer {
            tr(tr_lang, "cli.dataflow.multi_writer_flag", &[])
        } else {
            String::new()
        };
        let writers = if t.writers.is_empty() {
            "-".to_string()
        } else {
            t.writers.join(",")
        };
        let readers = if t.readers.is_empty() {
            "-".to_string()
        } else {
            t.readers.join(",")
        };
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
