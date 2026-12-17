use crate::analyzer::{
    FindReport, FocusFile, FocusReport, ImpactReport, OverviewReport, PathDecision,
};
use crate::schema::{BlockStatus, CheckReport, Severity};
use serde::Serialize;

pub const DEFAULT_MAX_TOKENS: usize = 220;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatOptions {
    pub max_tokens: usize,
    pub json: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            max_tokens: DEFAULT_MAX_TOKENS,
            json: false,
        }
    }
}

pub fn estimate_tokens(text: &str) -> usize {
    let mut total = 0usize;
    let mut word_len = 0usize;
    let mut punct_len = 0usize;

    for ch in text.chars() {
        if ch.is_whitespace() {
            if word_len > 0 {
                total += word_len.div_ceil(4);
                word_len = 0;
            }
            if punct_len > 0 {
                total += punct_len.div_ceil(2);
                punct_len = 0;
            }
        } else if ch.is_alphanumeric() || ch == '_' {
            if punct_len > 0 {
                total += punct_len.div_ceil(2);
                punct_len = 0;
            }
            word_len += 1;
        } else {
            if word_len > 0 {
                total += word_len.div_ceil(4);
                word_len = 0;
            }
            punct_len += 1;
        }
    }
    if word_len > 0 {
        total += word_len.div_ceil(4);
    }
    if punct_len > 0 {
        total += punct_len.div_ceil(2);
    }
    total
}

pub fn format_check(report: &CheckReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let status = if report.red_count == 0 { "OK" } else { "FAIL" };
    let mut header = format!(
        "{status} {} files · {} blocks · {} red · {} yellow",
        report.file_count, report.block_count, report.red_count, report.yellow_count
    );
    if report.red_count == 0 && report.yellow_count == 1 && report.findings.len() == 1 {
        if let Some(first) = report.findings.first() {
            let loc = first
                .path
                .as_deref()
                .map(short_file_name)
                .or(first.block_id.as_deref())
                .unwrap_or(&first.rule);
            header.push_str(&format!(" ({loc} {})", first.message));
            return apply_token_budget(&[header], opts.max_tokens, "use --json for full report");
        }
    }

    let mut lines = vec![header];
    for f in &report.findings {
        let sev = severity_label(f.severity);
        let target = f
            .path
            .as_deref()
            .or(f.block_id.as_deref())
            .unwrap_or("-");
        lines.push(format!("{sev} [{}] {target}: {}", f.rule, f.message));
    }

    apply_token_budget(&lines, opts.max_tokens, "use --json or focus <block>")
}

pub fn format_overview(report: &OverviewReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let mut lines = Vec::new();
    let zone_chips: Vec<String> = report
        .zones
        .iter()
        .map(|z| match z.display.as_deref() {
            Some(disp) if !disp.is_empty() => {
                format!("L{} {}({},{})", z.layer, z.id, z.blocks.len(), disp)
            }
            _ => format!("L{} {}({})", z.layer, z.id, z.blocks.len()),
        })
        .collect();
    lines.push(format!(
        "OVERVIEW {} ({} files · {} blocks · {} red · {} yellow)",
        report.project, report.file_count, report.block_count, report.red_count, report.yellow_count
    ));
    lines.push(format!("ZONES: {}", zone_chips.join(" · ")));

    for z in &report.zones {
        let block_items: Vec<String> = z
            .blocks
            .iter()
            .map(|b| {
                let mut meta = format!("{}f", b.file_count);
                if b.status == BlockStatus::Planned {
                    meta.push_str(",planned");
                }
                if b.red_count > 0 {
                    meta.push_str(&format!(",{}R", b.red_count));
                }
                if b.yellow_count > 0 {
                    meta.push_str(&format!(",{}Y", b.yellow_count));
                }
                format!("{}({meta})", b.id)
            })
            .collect();
        lines.push(format!(
            "L{} {}: {}",
            z.layer,
            z.id,
            if block_items.is_empty() {
                "-".to_string()
            } else {
                block_items.join(", ")
            }
        ));
    }

    if !report.unmapped_files.is_empty() {
        let preview = join_capped(&report.unmapped_files, 5, ", ");
        lines.push(format!(
            "DRIFT ({} unmapped): {preview}",
            report.unmapped_files.len()
        ));
    }

    apply_token_budget(&lines, opts.max_tokens, "narrow with --zone <id>")
}

pub fn format_find(report: &FindReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    if report.matches.is_empty() {
        return apply_token_budget(
            &[format!("NO MATCH \"{}\"", report.query)],
            opts.max_tokens,
            "try broader query",
        );
    }

    let mut lines = Vec::new();
    for m in &report.matches {
        let files_short: Vec<String> = m
            .files
            .iter()
            .take(3)
            .map(|p| short_file_name(p).to_string())
            .collect();
        let files_str = if files_short.is_empty() {
            "-".to_string()
        } else {
            files_short.join(",")
        };
        let block_part = match &m.block_id {
            Some(bid) => format!("block={bid}({files_str})"),
            None => format!("unmapped({files_str})"),
        };
        let mut line = format!("MATCH \"{}\": {block_part}", report.query);
        if !m.symbols.is_empty() {
            line.push_str(&format!(" sym={}", join_capped(&m.symbols, 6, ",")));
        } else if let Some(summary) = &m.summary {
            line.push_str(&format!(" — {summary}"));
        }
        lines.push(line);
    }

    apply_token_budget(&lines, opts.max_tokens, "narrow with --zone <id>")
}

pub fn format_focus(report: &FocusReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let status_str = match report.status {
        BlockStatus::Active => "active",
        BlockStatus::Planned => "planned",
        BlockStatus::Deprecated => "deprecated",
    };
    let tags_str = if report.tags.is_empty() {
        "-".to_string()
    } else {
        report.tags.join(",")
    };
    let mut header = format!(
        "FOCUS {} [L{} {} · {} · tags={}]",
        report.block_id, report.layer, report.zone_id, status_str, tags_str
    );
    if let Some(facade) = &report.facade {
        header.push_str(&format!(" facade={facade}"));
    }

    let mut lines = vec![
        header,
        format!("SUMMARY: {}", report.summary),
        format!(
            "CALLERS: [{}] · DEPS: [{}]",
            join_capped(&report.callers, 8, ","),
            join_capped(&report.dependencies, 8, ",")
        ),
    ];

    if !report.files.is_empty() {
        let mut ranked: Vec<&FocusFile> = report.files.iter().collect();
        ranked.sort_by(|a, b| {
            let a_facade = report.facade.as_deref() == Some(a.path.as_str());
            let b_facade = report.facade.as_deref() == Some(b.path.as_str());
            b_facade
                .cmp(&a_facade)
                .then_with(|| b.lines.cmp(&a.lines))
                .then_with(|| a.path.cmp(&b.path))
        });
        let shown: Vec<String> = ranked
            .iter()
            .take(6)
            .map(|f| format!("{}({}/{})", short_file_name(&f.path), f.lines, f.max_lines))
            .collect();
        let extra = report.files.len().saturating_sub(shown.len());
        let suffix = if extra > 0 {
            format!(" (+{extra})")
        } else {
            String::new()
        };
        lines.push(format!(
            "FILES ({}): {}{}",
            report.files.len(),
            shown.join(", "),
            suffix
        ));
    }

    for f in report.findings.iter().take(4) {
        let sev = severity_label(f.severity);
        let loc = f
            .path
            .as_deref()
            .map(short_file_name)
            .unwrap_or(&report.block_id);
        lines.push(format!("FINDING {sev} [{}] {loc}: {}", f.rule, f.message));
    }
    if report.findings.len() > 4 {
        lines.push(format!(
            "FINDINGS: +{} more (use --json)",
            report.findings.len() - 4
        ));
    }

    if !report.symbols.is_empty() {
        lines.push(format!("SYMBOLS: {}", join_capped(&report.symbols, 10, ",")));
    }
    if !report.flows.is_empty() {
        lines.push(format!("FLOWS: [{}]", report.flows.join(",")));
    }
    if !report.matrix_checks.is_empty() {
        lines.push(format!("MATRIX: {}", report.matrix_checks.join(" | ")));
    }

    let hint = if report.depth > 1 {
        "narrow with --depth 1"
    } else {
        "use --max-tokens <N> or --json"
    };
    apply_token_budget(&lines, opts.max_tokens, hint)
}

pub fn format_impact(report: &ImpactReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let depth_label = report
        .max_depth
        .map(|d| d.to_string())
        .unwrap_or_else(|| "all".to_string());
    let indirect_items: Vec<String> = report
        .indirect
        .iter()
        .map(|e| format!("{}({})", e.id, e.depth))
        .collect();
    let header = format!(
        "IMPACT {} (depth {}): direct=[{}] · indirect=[{}] · flows=[{}]",
        report.target,
        depth_label,
        join_capped(&report.direct, 8, ","),
        join_capped(&indirect_items, 8, ","),
        report.flows.join(",")
    );

    let mut lines = vec![header];
    if !report.affected_files.is_empty() {
        let shown: Vec<String> = report
            .affected_files
            .iter()
            .take(6)
            .map(|p| short_file_name(p).to_string())
            .collect();
        let extra = report.affected_files.len().saturating_sub(shown.len());
        let suffix = if extra > 0 {
            format!(" (+{extra})")
        } else {
            String::new()
        };
        lines.push(format!(
            "FILES ({}): {}{}",
            report.affected_files.len(),
            shown.join(", "),
            suffix
        ));
    }

    let hint = if report.max_depth == Some(1) {
        "use --max-tokens <N> or --json"
    } else {
        "narrow with --depth 1"
    };
    apply_token_budget(&lines, opts.max_tokens, hint)
}

pub fn format_path(decision: &PathDecision, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(decision);
    }

    if decision.allowed {
        let suffix = if decision.already_exists {
            " (exists)"
        } else {
            ""
        };
        return apply_token_budget(
            &[format!("ALLOW {} -> {}{}", decision.from, decision.to, suffix)],
            opts.max_tokens,
            "use --json",
        );
    }

    let reason_str: Vec<String> = decision
        .reasons
        .iter()
        .map(|r| format!("{} ({})", r.rule, r.detail))
        .collect();
    let mut line = format!(
        "DENY {} -> {}: {}",
        decision.from,
        decision.to,
        reason_str.join("; ")
    );
    if !decision.allowed_via.is_empty() {
        line.push_str(&format!(". Allowed via: {}", decision.allowed_via.join(", ")));
    }

    apply_token_budget(&[line], opts.max_tokens, "use --json")
}

fn severity_label(sev: Severity) -> &'static str {
    match sev {
        Severity::Red => "RED",
        Severity::Yellow => "YELLOW",
        Severity::Info => "INFO",
    }
}

fn to_pretty_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
}

fn short_file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn join_capped(items: &[String], limit: usize, sep: &str) -> String {
    if items.len() <= limit {
        return items.join(sep);
    }
    let shown: Vec<&str> = items.iter().take(limit).map(String::as_str).collect();
    format!("{}{sep}(+{})", shown.join(sep), items.len() - limit)
}

fn apply_token_budget(lines: &[String], max_tokens: usize, hint: &str) -> String {
    let budget = max_tokens.max(1);
    let full = lines.join("\n");
    if estimate_tokens(&full) <= budget {
        return full;
    }

    let mut kept: Vec<String> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let remaining = lines.len().saturating_sub(idx + 1);
        let mut candidate = kept.clone();
        candidate.push(line.clone());
        if remaining > 0 {
            candidate.push(format!("... (+{remaining} more; {hint})"));
        }
        if estimate_tokens(&candidate.join("\n")) <= budget {
            kept.push(line.clone());
        } else {
            break;
        }
    }

    if !kept.is_empty() {
        let remaining = lines.len().saturating_sub(kept.len());
        if remaining > 0 {
            let full_trailer = format!("... (+{remaining} more; {hint})");
            let with_full = format!("{}\n{full_trailer}", kept.join("\n"));
            if estimate_tokens(&with_full) <= budget {
                return with_full;
            }
            let short_trailer = format!("... (+{remaining})");
            let with_short = format!("{}\n{short_trailer}", kept.join("\n"));
            if estimate_tokens(&with_short) <= budget {
                return with_short;
            }
        } else {
            return kept.join("\n");
        }
    }

    // När rader kapas får svaret aldrig tyst utelämna kapningsmarkör (så länge budget >= 2).
    let first = lines.first().map(String::as_str).unwrap_or("");
    let remaining = lines.len().saturating_sub(1);
    if remaining > 0 {
        for trailer in [
            format!("... (+{remaining} more; {hint})"),
            format!("... (+{remaining})"),
        ] {
            let with_first = format!("{first}\n{trailer}");
            if estimate_tokens(&with_first) <= budget {
                return with_first;
            }
            let trailer_tokens = estimate_tokens(&trailer);
            if budget > trailer_tokens + 2 {
                let clipped = truncate_to_token_budget(first, budget - trailer_tokens);
                let combined = format!("{clipped}\n{trailer}");
                if estimate_tokens(&combined) <= budget {
                    return combined;
                }
            }
        }
    }

    truncate_to_token_budget(first, budget)
}

fn truncate_to_token_budget(text: &str, max_tokens: usize) -> String {
    let budget = max_tokens.max(1);
    if budget == 1 {
        return ".".to_string();
    }
    if estimate_tokens(text) <= budget {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let prefix: String = chars[..mid].iter().collect();
        let cand = format!("{prefix}...");
        if estimate_tokens(&cand) <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        if estimate_tokens("...") <= budget {
            "...".to_string()
        } else {
            ".".to_string()
        }
    } else {
        let prefix: String = chars[..lo].iter().collect();
        format!("{prefix}...")
    }
}
