#[path = "agent_format_brief.rs"]
mod agent_format_brief;
#[path = "agent_format_cleanup.rs"]
mod agent_format_cleanup;
#[path = "agent_format_dupes.rs"]
mod agent_format_dupes;
#[path = "agent_format_guard.rs"]
mod agent_format_guard;
#[path = "agent_format_heat.rs"]
mod agent_format_heat;
#[path = "agent_format_hotspots.rs"]
mod agent_format_hotspots;
#[path = "agent_format_i18n.rs"]
mod agent_format_i18n;
#[path = "agent_format_lenses.rs"]
mod agent_format_lenses;
#[path = "agent_format_review.rs"]
mod agent_format_review;
#[path = "agent_format_setup.rs"]
mod agent_format_setup;
#[path = "agent_format_state.rs"]
mod agent_format_state;
#[path = "agent_format_trend.rs"]
mod agent_format_trend;
#[path = "agent_format_v2_deep.rs"]
mod agent_format_v2_deep;
#[path = "agent_format_v2_rails.rs"]
mod agent_format_v2_rails;
#[path = "agent_format_write.rs"]
mod agent_format_write;

pub use agent_format_brief::{format_brief, DEFAULT_BRIEF_MAX_TOKENS};
pub use agent_format_cleanup::format_cleanup;
pub use agent_format_dupes::format_dupes;
pub use agent_format_guard::format_guard;
pub use agent_format_heat::format_heat;
pub use agent_format_hotspots::format_hotspots;
pub use agent_format_i18n::OutputLang;
pub use agent_format_lenses::{
    format_api, format_diff, format_edge_detail, format_flow, format_matrix, format_refs,
};
pub use agent_format_review::format_review;
pub use agent_format_setup::format_setup;
pub use agent_format_state::format_state;
pub use agent_format_trend::format_trend;
pub use agent_format_write::{format_patch_result, format_proposal_written};

use crate::analyzer::{
    CycleCutAdvice, DataflowReport, FindReport, FocusFile, FocusReport, ImpactReport,
    MissionCheckReport, OverviewReport, PathDecision, RemediationPlanReport, SplitReport,
    TaskContextReport, WhatIfReport,
};
use crate::schema::{ArchSpec, BlockStatus, CheckReport, Severity};
use agent_format_i18n::{
    format_init_lines, labels_for, localize_finding_message, localize_path_reason,
};
use serde::Serialize;

pub const DEFAULT_MAX_TOKENS: usize = 220;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatOptions {
    pub max_tokens: usize,
    pub json: bool,
    pub lang: OutputLang,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            max_tokens: DEFAULT_MAX_TOKENS,
            json: false,
            lang: OutputLang::En,
        }
    }
}

pub fn estimate_tokens(text: &str) -> usize {
    let mut total = 0usize;
    let mut word_len = 0usize;
    let mut punct_len = 0usize;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if word_len > 0 { total += word_len.div_ceil(4); word_len = 0; }
            if punct_len > 0 { total += punct_len.div_ceil(2); punct_len = 0; }
        } else if ch.is_alphanumeric() || ch == '_' {
            if punct_len > 0 { total += punct_len.div_ceil(2); punct_len = 0; }
            word_len += 1;
        } else {
            if word_len > 0 { total += word_len.div_ceil(4); word_len = 0; }
            punct_len += 1;
        }
    }
    if word_len > 0 { total += word_len.div_ceil(4); }
    if punct_len > 0 { total += punct_len.div_ceil(2); }
    total
}

pub fn format_init(spec: &ArchSpec, target_path: &str, written: bool, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(spec);
    }
    let (lines, hint) = format_init_lines(spec, target_path, written, opts.lang);
    let l = labels_for(opts.lang);
    apply_token_budget(&lines, opts.max_tokens, hint, l.more_word)
}

pub fn format_check(report: &CheckReport, opts: &FormatOptions) -> String {
    format_check_with_cuts(report, &[], opts)
}

pub fn format_check_with_cuts(
    report: &CheckReport,
    cycle_cuts: &[CycleCutAdvice],
    opts: &FormatOptions,
) -> String {
    if opts.json {
        if cycle_cuts.is_empty() {
            return to_pretty_json(report);
        }
        #[derive(Serialize)]
        struct CheckReportWithCuts<'a> {
            #[serde(flatten)]
            report: &'a CheckReport,
            cycle_cuts: &'a [CycleCutAdvice],
        }
        return to_pretty_json(&CheckReportWithCuts { report, cycle_cuts });
    }
    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    let status = if report.red_count == 0 { l.ok } else { l.fail };
    let mut header = format!(
        "{status} {} {} · {} {} · {} {} · {} {}",
        report.file_count, l.files_word, report.block_count, l.blocks_word,
        report.red_count, l.red_word, report.yellow_count, l.yellow_word
    );
    if report.red_count == 0 && report.yellow_count == 1 && report.findings.len() == 1 && cycle_cuts.is_empty() {
        if let Some(first) = report.findings.first() {
            let loc = first
                .path
                .as_deref()
                .map(short_file_name)
                .or(first.block_id.as_deref())
                .unwrap_or(&first.rule);
            let msg = localize_finding_message(&first.rule, &first.message, opts.lang);
            header.push_str(&format!(" ({loc} {msg})"));
            return apply_token_budget(&[header], opts.max_tokens, l.use_json_hint, l.more_word);
        }
    }
    let mut lines = vec![header];
    for f in &report.findings {
        let sev = severity_label(f.severity);
        let target = f.path.as_deref().or(f.block_id.as_deref()).unwrap_or("-");
        let msg = localize_finding_message(&f.rule, &f.message, opts.lang);
        lines.push(format!("{sev} [{}] {target}: {msg}", f.rule));
    }
    for advice in cycle_cuts {
        let c = &advice.best_cut;
        let label = if sv { "KLIPP" } else { "CUT" };
        let ref_word = match (sv, c.ref_count) {
            (true, 1) => "ref",
            (true, _) => "ref",
            (false, 1) => "ref",
            (false, _) => "refs",
        };
        let rule_suffix = if c.has_rule_violation {
            if sv { ", regelbrott" } else { ", violation" }
        } else {
            ""
        };
        lines.push(format!(
            "{label}: {} -> {} ({} {ref_word}{rule_suffix})",
            c.from, c.to, c.ref_count
        ));
    }
    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_overview(report: &OverviewReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let mut lines = Vec::new();
    let zone_chips: Vec<String> = report
        .zones
        .iter()
        .map(|z| match z.display.as_deref() {
            Some(disp) if !disp.is_empty() => format!("L{} {}({},{})", z.layer, z.id, z.blocks.len(), disp),
            _ => format!("L{} {}({})", z.layer, z.id, z.blocks.len()),
        })
        .collect();
    lines.push(format!(
        "{} {} ({} {} · {} {} · {} {} · {} {})",
        l.overview, report.project, report.file_count, l.files_word,
        report.block_count, l.blocks_word, report.red_count, l.red_word,
        report.yellow_count, l.yellow_word
    ));
    lines.push(format!("{}: {}", l.zones, zone_chips.join(" · ")));

    for z in &report.zones {
        let block_items: Vec<String> = z
            .blocks
            .iter()
            .map(|b| {
                let mut meta = format!("{}f", b.file_count);
                if b.status == BlockStatus::Planned { meta.push_str(&format!(",{}", l.planned)); }
                if b.red_count > 0 { meta.push_str(&format!(",{}R", b.red_count)); }
                if b.yellow_count > 0 { meta.push_str(&format!(",{}Y", b.yellow_count)); }
                format!("{}({meta})", b.id)
            })
            .collect();
        lines.push(format!(
            "L{} {}: {}",
            z.layer, z.id,
            if block_items.is_empty() { "-".to_string() } else { block_items.join(", ") }
        ));
    }
    if !report.unmapped_files.is_empty() {
        let preview = join_capped(&report.unmapped_files, 5, ", ");
        lines.push(format!("{} ({} {}): {preview}", l.drift, report.unmapped_files.len(), l.unmapped));
    }
    apply_token_budget(&lines, opts.max_tokens, l.narrow_zone_hint, l.more_word)
}

pub fn format_find(report: &FindReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    if report.matches.is_empty() && report.doc_matches.is_empty() && report.canonical_matches.is_empty() {
        return apply_token_budget(
            &[format!("{} \"{}\"", l.no_match, report.query)],
            opts.max_tokens, l.broad_query_hint, l.more_word,
        );
    }
    let mut lines = Vec::new();
    for m in &report.matches {
        let files_short: Vec<String> = m.files.iter().take(3).map(|p| short_file_name(p).to_string()).collect();
        let files_str = if files_short.is_empty() { "-".to_string() } else { files_short.join(",") };
        let block_part = match &m.block_id {
            Some(bid) => format!("{}{bid}({files_str})", l.block_eq),
            None => format!("{}({files_str})", l.unmapped_tag),
        };
        let mut line = format!("{} \"{}\": {block_part}", l.match_word, report.query);
        if !m.symbols.is_empty() {
            line.push_str(&format!(" sym={}", join_capped(&m.symbols, 6, ",")));
        } else if let Some(summary) = &m.summary {
            line.push_str(&format!(" — {summary}"));
        }
        lines.push(line);
    }
    for d in &report.doc_matches {
        let status_mark = if d.exists { "" } else { " [MISSING]" };
        let blk = if d.blocks.is_empty() {
            String::new()
        } else {
            format!(" blocks={}", d.blocks.join(","))
        };
        let head = if d.headings.is_empty() {
            String::new()
        } else {
            format!(" h={}", join_capped(&d.headings, 3, " / "))
        };
        lines.push(format!(
            "{} \"{}\": {}({}){status_mark}{blk}{head}",
            l.doc_tag, report.query, d.doc_id, d.path
        ));
    }
    let canon_tag = if opts.lang == OutputLang::Sv { "OFFICIELL" } else { "CANONICAL" };
    for c in &report.canonical_matches {
        let owners = join_capped(&c.owner_paths, 2, ",");
        let syms = if c.owner_symbols.is_empty() {
            String::new()
        } else {
            format!(" sym={}", join_capped(&c.owner_symbols, 4, ","))
        };
        lines.push(format!(
            "{canon_tag} \"{}\": {}({owners}){syms} — {}",
            report.query, c.id, c.summary
        ));
    }
    apply_token_budget(&lines, opts.max_tokens, l.narrow_zone_hint, l.more_word)
}

pub fn format_focus(report: &FocusReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let status_str = match (report.status, opts.lang) {
        (BlockStatus::Active, OutputLang::Sv) => "aktiv",
        (BlockStatus::Planned, OutputLang::Sv) => "planerad",
        (BlockStatus::Deprecated, OutputLang::Sv) => "utgående",
        (BlockStatus::Active, OutputLang::En) => "active",
        (BlockStatus::Planned, OutputLang::En) => "planned",
        (BlockStatus::Deprecated, OutputLang::En) => "deprecated",
    };
    let tags_str = if report.tags.is_empty() { "-".to_string() } else { report.tags.join(",") };
    let mut header = format!(
        "{} {} [L{} {} · {} · tags={}]",
        l.focus, report.block_id, report.layer, report.zone_id, status_str, tags_str
    );
    if let Some(facade) = &report.facade {
        header.push_str(&format!(" facade={facade}"));
    }
    let mut lines = vec![
        header,
        format!("{}: {}", l.summary, report.summary),
        format!(
            "{}: [{}] · {}: [{}]",
            l.callers, join_capped(&report.callers, 8, ","),
            l.deps, join_capped(&report.dependencies, 8, ",")
        ),
    ];
    if !report.files.is_empty() {
        let mut ranked: Vec<&FocusFile> = report.files.iter().collect();
        ranked.sort_by(|a, b| {
            let af = report.facade.as_deref() == Some(a.path.as_str());
            let bf = report.facade.as_deref() == Some(b.path.as_str());
            bf.cmp(&af).then_with(|| b.lines.cmp(&a.lines)).then_with(|| a.path.cmp(&b.path))
        });
        let items: Vec<String> = ranked
            .iter()
            .map(|f| format!("{}({}/{})", short_file_name(&f.path), f.lines, f.max_lines))
            .collect();
        lines.push(format!("{} ({}): {}", l.files_upper, report.files.len(), format_files_preview(&items, 6)));
    }
    for f in report.findings.iter().take(4) {
        let sev = severity_label(f.severity);
        let loc = f.path.as_deref().map(short_file_name).unwrap_or(&report.block_id);
        let msg = localize_finding_message(&f.rule, &f.message, opts.lang);
        lines.push(format!("{} {sev} [{}] {loc}: {msg}", l.finding, f.rule));
    }
    if report.findings.len() > 4 {
        lines.push(format!("{}: +{} {} ({})", l.findings, report.findings.len() - 4, l.more_word, l.use_json_hint));
    }
    if !report.symbols.is_empty() {
        lines.push(format!("{}: {}", l.symbols, join_capped(&report.symbols, 10, ",")));
    }
    if !report.flows.is_empty() {
        lines.push(format!("{}: [{}]", l.flows, report.flows.join(",")));
    }
    if !report.matrix_checks.is_empty() {
        lines.push(format!("{}: {}", l.matrix, report.matrix_checks.join(" | ")));
    }
    if !report.docs.is_empty() {
        let doc_items: Vec<String> = report.docs.iter().map(|d| format!("{}({})", d.id, d.path)).collect();
        lines.push(format!("{}: {}", l.docs_upper, doc_items.join(", ")));
    }
    if !report.tests.is_empty() {
        let test_items: Vec<String> = report.tests.iter().map(|t| t.path.clone()).collect();
        let label = if opts.lang == OutputLang::Sv { "TESTER" } else { "TESTS" };
        lines.push(format!("{label} ({}): {}", report.tests.len(), join_capped(&test_items, 6, ", ")));
    }
    let hint = if report.depth > 1 { l.narrow_depth_hint } else { l.use_json_hint };
    apply_token_budget(&lines, opts.max_tokens, hint, l.more_word)
}

pub fn format_impact(report: &ImpactReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }
    let l = labels_for(opts.lang);
    let depth_label = report.max_depth.map(|d| d.to_string()).unwrap_or_else(|| l.all_word.to_string());
    let indirect_items: Vec<String> = report.indirect.iter().map(|e| format!("{}({})", e.id, e.depth)).collect();
    let header = format!(
        "{} {} ({} {}): {}=[{}] · {}=[{}] · {}=[{}]",
        l.impact, report.target, l.depth, depth_label,
        l.direct, join_capped(&report.direct, 8, ","),
        l.indirect, join_capped(&indirect_items, 8, ","),
        l.flows.to_lowercase(), report.flows.join(",")
    );
    let mut lines = vec![header];
    if !report.affected_files.is_empty() {
        let items: Vec<String> = report.affected_files.iter().map(|p| short_file_name(p).to_string()).collect();
        lines.push(format!("{} ({}): {}", l.files_upper, report.affected_files.len(), format_files_preview(&items, 6)));
    }
    let hint = if report.max_depth == Some(1) { l.use_json_hint } else { l.narrow_depth_hint };
    apply_token_budget(&lines, opts.max_tokens, hint, l.more_word)
}

pub fn format_path(decision: &PathDecision, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(decision);
    }
    let l = labels_for(opts.lang);
    if decision.allowed {
        let suffix = if decision.already_exists { l.exists_tag } else { "" };
        return apply_token_budget(
            &[format!("{} {} -> {}{}", l.allow, decision.from, decision.to, suffix)],
            opts.max_tokens, l.use_json_hint, l.more_word,
        );
    }
    let reason_str: Vec<String> = decision
        .reasons
        .iter()
        .map(|r| {
            let detail = localize_path_reason(&r.rule, &r.detail, opts.lang);
            format!("{} ({detail})", r.rule)
        })
        .collect();
    let mut line = format!("{} {} -> {}: {}", l.deny, decision.from, decision.to, reason_str.join("; "));
    if !decision.allowed_via.is_empty() {
        line.push_str(&format!(". {}: {}", l.allowed_via, decision.allowed_via.join(", ")));
    }
    apply_token_budget(&[line], opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_mission_check(report: &MissionCheckReport, opts: &FormatOptions) -> String {
    if opts.json { return to_pretty_json(report); }
    let l = labels_for(opts.lang);
    apply_token_budget(&agent_format_v2_rails::mission_check_lines(report, opts.lang), opts.max_tokens, l.use_json_hint, l.more_word)
}
pub fn format_task_context(report: &TaskContextReport, opts: &FormatOptions) -> String {
    if opts.json { return to_pretty_json(report); }
    let l = labels_for(opts.lang);
    apply_section_token_budget(&agent_format_v2_rails::task_context_lines(report, opts.lang), opts.max_tokens, l.use_json_hint, opts.lang == OutputLang::Sv)
}
pub fn format_remediation_plan(report: &RemediationPlanReport, opts: &FormatOptions) -> String {
    if opts.json { return to_pretty_json(report); }
    let l = labels_for(opts.lang);
    apply_section_token_budget(&agent_format_v2_rails::remediation_plan_lines(report, opts.lang), opts.max_tokens, l.use_json_hint, opts.lang == OutputLang::Sv)
}
pub fn format_whatif(report: &WhatIfReport, opts: &FormatOptions) -> String {
    if opts.json { return to_pretty_json(report); }
    let (lines, hint, more) = agent_format_v2_deep::whatif_lines(report, opts.lang);
    apply_token_budget(&lines, opts.max_tokens, hint, more)
}
pub fn format_split(report: &SplitReport, opts: &FormatOptions) -> String {
    if opts.json { return to_pretty_json(report); }
    let (lines, hint, more) = agent_format_v2_deep::split_lines(report, opts.lang);
    apply_token_budget(&lines, opts.max_tokens, hint, more)
}
pub fn format_dataflow(report: &DataflowReport, opts: &FormatOptions) -> String {
    if opts.json { return to_pretty_json(report); }
    let (lines, hint, more) = agent_format_v2_deep::dataflow_lines(report, opts.lang);
    apply_token_budget(&lines, opts.max_tokens, hint, more)
}

pub(super) fn severity_label(sev: Severity) -> &'static str {
    match sev { Severity::Red => "RED", Severity::Yellow => "YELLOW", Severity::Info => "INFO" }
}
pub(super) fn to_pretty_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
}
pub(super) fn short_file_name(path: &str) -> &str { path.rsplit('/').next().unwrap_or(path) }
pub(super) fn join_capped(items: &[String], limit: usize, sep: &str) -> String {
    if items.len() <= limit { return items.join(sep); }
    let shown: Vec<&str> = items.iter().take(limit).map(String::as_str).collect();
    format!("{}{sep}(+{})", shown.join(sep), items.len() - limit)
}
fn format_files_preview(items: &[String], limit: usize) -> String {
    if items.len() <= limit { return items.join(", "); }
    let shown: Vec<&str> = items.iter().take(limit).map(String::as_str).collect();
    format!("{} (+{})", shown.join(", "), items.len() - limit)
}

pub(super) fn append_fitting_trailer(prefix: &str, remaining: usize, hint: &str, more: &str, budget: usize) -> Option<String> {
    for trailer in [format!("... (+{remaining} {more}; {hint})"), format!("... (+{remaining})")] {
        let combined = format!("{prefix}\n{trailer}");
        if estimate_tokens(&combined) <= budget { return Some(combined); }
    }
    None
}

pub(super) fn apply_section_token_budget(lines: &[String], max_tokens: usize, hint: &str, sv: bool) -> String {
    let budget = max_tokens.max(1);
    let full = lines.join("\n");
    if estimate_tokens(&full) <= budget { return full; }
    let more = if sv { "fler" } else { "more" };
    let mut kept: Vec<String> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let remaining = lines.len().saturating_sub(idx + 1);
        let mut candidate = kept.clone();
        candidate.push(line.clone());
        if remaining > 0 { candidate.push(format!("... (+{remaining} {more}; {hint})")); }
        if estimate_tokens(&candidate.join("\n")) <= budget { kept.push(line.clone()); } else { break; }
    }
    while kept.len() > 1 && kept.last().is_some_and(|l| l.ends_with("):") && !l.starts_with("- ")) {
        kept.pop();
    }
    if !kept.is_empty() {
        let remaining = lines.len().saturating_sub(kept.len());
        let prefix = kept.join("\n");
        if remaining == 0 { return prefix; }
        if let Some(fitted) = append_fitting_trailer(&prefix, remaining, hint, more, budget) { return fitted; }
    }
    apply_token_budget(lines, max_tokens, hint, more)
}

pub(super) fn apply_token_budget(lines: &[String], max_tokens: usize, hint: &str, more: &str) -> String {
    let budget = max_tokens.max(1);
    let full = lines.join("\n");
    if estimate_tokens(&full) <= budget { return full; }
    let mut kept: Vec<String> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let remaining = lines.len().saturating_sub(idx + 1);
        let mut candidate = kept.clone();
        candidate.push(line.clone());
        if remaining > 0 { candidate.push(format!("... (+{remaining} {more}; {hint})")); }
        if estimate_tokens(&candidate.join("\n")) <= budget { kept.push(line.clone()); } else { break; }
    }
    if !kept.is_empty() {
        let remaining = lines.len().saturating_sub(kept.len());
        let prefix = kept.join("\n");
        if remaining == 0 { return prefix; }
        if let Some(fitted) = append_fitting_trailer(&prefix, remaining, hint, more, budget) { return fitted; }
    }
    let first = lines.first().map(String::as_str).unwrap_or("");
    let remaining = lines.len().saturating_sub(1);
    if remaining > 0 {
        if let Some(fitted) = append_fitting_trailer(first, remaining, hint, more, budget) { return fitted; }
        for trailer in [format!("... (+{remaining} {more}; {hint})"), format!("... (+{remaining})")] {
            let tt = estimate_tokens(&trailer);
            if budget > tt + 2 {
                let clipped = truncate_to_token_budget(first, budget - tt);
                let combined = format!("{clipped}\n{trailer}");
                if estimate_tokens(&combined) <= budget { return combined; }
            }
        }
    }
    truncate_to_token_budget(first, budget)
}

fn truncate_to_token_budget(text: &str, max_tokens: usize) -> String {
    let budget = max_tokens.max(1);
    if budget == 1 { return ".".to_string(); }
    if estimate_tokens(text) <= budget { return text.to_string(); }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cand = format!("{}...", chars[..mid].iter().collect::<String>());
        if estimate_tokens(&cand) <= budget { lo = mid; } else { hi = mid - 1; }
    }
    if lo == 0 {
        if estimate_tokens("...") <= budget { "...".to_string() } else { ".".to_string() }
    } else {
        format!("{}...", chars[..lo].iter().collect::<String>())
    }
}
