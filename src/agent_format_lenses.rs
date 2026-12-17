use super::agent_format_i18n::{labels_for, localize_finding_message, OutputLang};
use super::{apply_token_budget, join_capped, severity_label, to_pretty_json, FormatOptions};
use crate::analyzer::{ArchDiffReport, FlowReport, MatrixCellStatus, MatrixReport};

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
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}
