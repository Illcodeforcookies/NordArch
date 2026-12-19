use super::agent_format_i18n::{labels_for, OutputLang};
use super::{apply_token_budget, to_pretty_json, FormatOptions};
use crate::analyzer::TrendReport;

fn format_delta(val: i64) -> String {
    if val > 0 {
        format!("+{val}")
    } else {
        val.to_string()
    }
}

fn truncate_subject(raw: &str, max_chars: usize) -> String {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return "-".to_string();
    }
    let count = trimmed.chars().count();
    if count <= max_chars {
        return trimmed.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let prefix: String = trimmed.chars().take(keep).collect();
    format!("{}…", prefix.trim_end())
}

pub fn format_trend(report: &TrendReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;

    if report.points.is_empty() {
        let empty_msg = if sv {
            format!("TREND {} (0 commits): inga mätpunkter.", report.project)
        } else {
            format!("TREND {} (0 commits): no data points.", report.project)
        };
        return apply_token_budget(
            &[empty_msg],
            opts.max_tokens,
            l.use_json_hint,
            l.more_word,
        );
    }

    let n = report.points.len();
    let dr = format_delta(report.delta_red);
    let dy = format_delta(report.delta_yellow);
    let dc = format_delta(report.delta_cycles);
    let df = format_delta(report.delta_files);

    let header = if sv {
        format!(
            "TREND {} ({n} commits) · Δ röda:{dr} · Δ gula:{dy} · Δ cirklar:{dc} · Δ filer:{df}",
            report.project
        )
    } else {
        format!(
            "TREND {} ({n} commits) · Δ red:{dr} · Δ yellow:{dy} · Δ cycles:{dc} · Δ files:{df}",
            report.project
        )
    };

    let mut lines = Vec::with_capacity(n + 1);
    lines.push(header);

    for p in &report.points {
        let subj = truncate_subject(&p.subject, 48);
        let row = if sv {
            format!(
                "{} {} | Filer:{} · Röda:{} · Gula:{} · Cirklar:{} · Kanter:{} | {subj}",
                p.date,
                p.short_commit,
                p.file_count,
                p.red_count,
                p.yellow_count,
                p.cycle_count,
                p.block_edge_count
            )
        } else {
            format!(
                "{} {} | Files:{} · Red:{} · Yellow:{} · Cycles:{} · Edges:{} | {subj}",
                p.date,
                p.short_commit,
                p.file_count,
                p.red_count,
                p.yellow_count,
                p.cycle_count,
                p.block_edge_count
            )
        };
        lines.push(row);
    }

    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}
