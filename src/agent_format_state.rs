use super::{apply_section_token_budget, to_pretty_json, FormatOptions, OutputLang};
use crate::analyzer::StateReport;
use crate::schema::StateSignalKind;

fn kind_tag(kind: StateSignalKind, sv: bool) -> &'static str {
    match (kind, sv) {
        (StateSignalKind::GlobalMutable, true) => "globalt-mut",
        (StateSignalKind::GlobalMutable, false) => "global-mut",
        (StateSignalKind::GlobalShared, true) => "globalt-delat",
        (StateSignalKind::GlobalShared, false) => "global-shared",
        (StateSignalKind::EnvClockRandom, true) => "omgivning",
        (StateSignalKind::EnvClockRandom, false) => "env/clock",
        (StateSignalKind::FlagCluster, true) => "flagg-kluster",
        (StateSignalKind::FlagCluster, false) => "flag-cluster",
    }
}

pub fn format_state(report: &StateReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let sv = opts.lang == OutputLang::Sv;
    let mut scope_parts = Vec::new();
    if let Some(b) = &report.block_filter {
        scope_parts.push(if sv { format!("kloss={b}") } else { format!("block={b}") });
    }
    if let Some(z) = &report.zone_filter {
        scope_parts.push(if sv { format!("zon={z}") } else { format!("zone={z}") });
    }
    if report.pure_only {
        scope_parts.push("pure".to_string());
    }
    let scope = if scope_parts.is_empty() {
        String::new()
    } else {
        format!(" [{}]", scope_parts.join(", "))
    };

    let header = if sv {
        format!(
            "TILLSTÅND {}{scope} [kind={}] | pure-brott={} globalt={} omgivning={} flaggor={}",
            report.project,
            report.kind_filter,
            report.total_pure_violations,
            report.total_global,
            report.total_env,
            report.total_flags
        )
    } else {
        format!(
            "STATE {}{scope} [kind={}] | pure-violations={} global={} env={} flags={}",
            report.project,
            report.kind_filter,
            report.total_pure_violations,
            report.total_global,
            report.total_env,
            report.total_flags
        )
    };

    let mut lines = vec![header];
    if report.kind_filter == "default" && report.total_flags > 0 {
        lines.push(if sv {
            format!(
                "TIPS: {} flagg-kluster döljs i standardläget — lägg till --kind flags för att söka dem.",
                report.total_flags
            )
        } else {
            format!(
                "HINT: {} flag clusters hidden in default view — pass --kind flags to inspect them.",
                report.total_flags
            )
        });
    }

    if report.findings.is_empty() {
        lines.push(if sv {
            "Inga matchande implicita tillståndssignaler.".to_string()
        } else {
            "No matching implicit state signals.".to_string()
        });
        return apply_section_token_budget(&lines, opts.max_tokens, "nordarch state --json", sv);
    }

    for f in &report.findings {
        let prefix = if f.is_pure_violation {
            "[PURE!] "
        } else if f.is_pure {
            "[pure] "
        } else {
            ""
        };
        let block_tag = f.block_id.as_deref().unwrap_or("-");
        let detail_part = if f.kind == StateSignalKind::FlagCluster && f.count > 0 {
            if f.detail.is_empty() {
                format!(" ({} bool)", f.count)
            } else {
                format!(" ({} bool: {})", f.count, f.detail)
            }
        } else if !f.detail.is_empty() && f.detail != f.name {
            format!(" ({})", f.detail)
        } else {
            String::new()
        };
        lines.push(format!(
            "- {prefix}[{block_tag}] {}:{} | {} {}{detail_part}",
            f.path,
            f.line,
            kind_tag(f.kind, sv),
            f.name
        ));
    }

    if report.truncated {
        lines.push(if sv {
            format!(
                "... visar {} av {} träffar (använd --limit eller --json)",
                report.findings.len(),
                report.total_matched
            )
        } else {
            format!(
                "... showing {} of {} hits (use --limit or --json)",
                report.findings.len(),
                report.total_matched
            )
        });
    }

    apply_section_token_budget(&lines, opts.max_tokens, "nordarch state --json", sv)
}
