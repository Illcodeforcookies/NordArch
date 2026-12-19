use super::{
    apply_section_token_budget, short_file_name, to_pretty_json, FormatOptions, OutputLang,
};
use crate::analyzer::HeatReport;

pub fn format_heat(report: &HeatReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let sv = opts.lang == OutputLang::Sv;
    let mut scope_parts = Vec::new();
    if let Some(zf) = &report.zone_filter {
        scope_parts.push(if sv {
            format!("zon={zf}")
        } else {
            format!("zone={zf}")
        });
    }
    let scope = if scope_parts.is_empty() {
        String::new()
    } else {
        format!(" [{}]", scope_parts.join(" "))
    };
    let bulk_note = if report.skipped_bulk_commits > 0 {
        if sv {
            format!(" (masscommits={})", report.skipped_bulk_commits)
        } else {
            format!(" (bulk_skipped={})", report.skipped_bulk_commits)
        }
    } else {
        String::new()
    };

    let header = if sv {
        format!(
            "ÄNDRINGSHETTA {} ({}d){scope} | commits={} heta={} dolda_kopplingar={}{bulk_note}",
            report.project,
            report.window_days,
            report.analyzed_commits,
            report.hot_block_count,
            report.hidden_couplings.len()
        )
    } else {
        format!(
            "CHANGE HEAT {} ({}d){scope} | commits={} hot={} hidden_couplings={}{bulk_note}",
            report.project,
            report.window_days,
            report.analyzed_commits,
            report.hot_block_count,
            report.hidden_couplings.len()
        )
    };

    let mut lines = vec![header];
    if report.commit_limit_reached {
        lines.push(if sv {
            format!(
                "OBS: Visar senaste {} commits (säkerhetstak för Git-historik nått).",
                report.commit_limit
            )
        } else {
            format!(
                "NOTE: Showing latest {} commits (Git history safety cap reached).",
                report.commit_limit
            )
        });
    }
    if report.blocks.is_empty() && report.hidden_couplings.is_empty() {
        lines.push(if sv {
            format!(
                "Inga källkodsändringar hittades under de senaste {} dagarna.",
                report.window_days
            )
        } else {
            format!(
                "No source changes found in the last {} days.",
                report.window_days
            )
        });
        return apply_section_token_budget(&lines, opts.max_tokens, "nordarch heat --json", sv);
    }

    if !report.hidden_couplings.is_empty() {
        lines.push(if sv {
            format!(
                "DOLDA GIT-KOPPLINGAR (utan kodpil, {}):",
                report.hidden_couplings.len()
            )
        } else {
            format!(
                "HIDDEN GIT COUPLINGS (no code edge, {}):",
                report.hidden_couplings.len()
            )
        });
        for c in &report.hidden_couplings {
            let fa: Vec<&str> = c.files_a.iter().take(2).map(|p| short_file_name(p)).collect();
            let fb: Vec<&str> = c.files_b.iter().take(2).map(|p| short_file_name(p)).collect();
            lines.push(format!(
                "- {} <-> {} | {}c ({}% / {}%) [{} | {}]",
                c.block_a,
                c.block_b,
                c.shared_commits,
                c.confidence_pct,
                c.jaccard_pct,
                fa.join(","),
                fb.join(",")
            ));
        }
    }

    if !report.blocks.is_empty() {
        lines.push(if sv {
            format!("HETA KLOSSAR ({}):", report.blocks.len())
        } else {
            format!("HOT BLOCKS ({}):", report.blocks.len())
        });
        for b in &report.blocks {
            lines.push(format!(
                "- {} [{}] {}c (+{}/-{}) {}%",
                b.block_id, b.zone_id, b.commits, b.lines_added, b.lines_deleted, b.heat_pct
            ));
        }
    }

    apply_section_token_budget(&lines, opts.max_tokens, "nordarch heat --json", sv)
}
