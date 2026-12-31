use super::agent_format_i18n::{labels_for, localize_finding_message, OutputLang};
use super::{
    apply_token_budget, join_capped, severity_label, short_file_name, to_pretty_json, FormatOptions,
};
use crate::analyzer::{BriefReport, CycleCutAdvice, TestMatchKind};
use crate::schema::BlockStatus;

pub const DEFAULT_BRIEF_MAX_TOKENS: usize = 480;

pub fn format_brief(report: &BriefReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    let status_str = match (report.status, opts.lang) {
        (BlockStatus::Active, OutputLang::Sv) => "aktiv",
        (BlockStatus::Planned, OutputLang::Sv) => "planerad",
        (BlockStatus::Deprecated, OutputLang::Sv) => "utgående",
        (BlockStatus::Active, OutputLang::En) => "active",
        (BlockStatus::Planned, OutputLang::En) => "planned",
        (BlockStatus::Deprecated, OutputLang::En) => "deprecated",
    };

    let tags_str = if report.tags.is_empty() {
        "-".to_string()
    } else {
        report.tags.join(",")
    };
    let mut header = format!(
        "BRIEF {} [L{} {} · {} · {}={}]",
        report.block_id,
        report.layer,
        report.zone_id,
        status_str,
        if sv { "taggar" } else { "tags" },
        tags_str
    );
    if let Some(facade) = &report.facade {
        header.push_str(&format!(
            " {}={facade}",
            if sv { "fasad" } else { "facade" }
        ));
    }

    let mut lines = vec![
        BriefLine::body(header),
        BriefLine::body(format!("{}: {}", l.summary, report.summary)),
    ];

    let allowed_str = if report.allowed_zone_deps.is_empty() {
        "-".to_string()
    } else {
        report.allowed_zone_deps.join(",")
    };
    let forbid_str = if report.forbid_rules.is_empty() {
        "-".to_string()
    } else {
        join_capped(&report.forbid_rules, 3, "; ")
    };
    lines.push(BriefLine::body(format!(
        "{}: {}=[{}] · {}=[{}]",
        if sv { "REGLER" } else { "RULES" },
        if sv { "tillåtna" } else { "allowed" },
        allowed_str,
        if sv { "förbjudna" } else { "forbid" },
        forbid_str
    )));
    lines.push(BriefLine::body(if sv {
        "REGEL: Läs alltid källfilerna som ska ändras före redigering.".to_string()
    } else {
        "RULE: Always read the source files you modify before editing.".to_string()
    }));

    if !report.files.is_empty() {
        let items: Vec<String> = report
            .files
            .iter()
            .map(|f| format!("{} {}/{}", f.path, f.lines, f.max_lines))
            .collect();
        lines.push(BriefLine::body(format!(
            "{} ({}): {}",
            l.files_upper,
            report.files.len(),
            join_capped(&items, 3, ", ")
        )));
    }

    if !report.impact_blocks.is_empty() {
        lines.push(BriefLine::body(format!(
            "{}: [{}]",
            l.impact,
            join_capped(&report.impact_blocks, 8, ", ")
        )));
    }

    for f in report.findings.iter().take(4) {
        let sev = severity_label(f.severity);
        let loc = f
            .path
            .as_deref()
            .map(short_file_name)
            .unwrap_or(&report.block_id);
        let msg = localize_finding_message(&f.rule, &f.message, opts.lang);
        lines.push(BriefLine::body(format!("{} {sev} [{}] {loc}: {msg}", l.finding, f.rule)));
    }
    if report.findings.len() > 4 {
        lines.push(BriefLine::body(format!(
            "{}: +{} {} ({})",
            l.findings,
            report.findings.len() - 4,
            l.more_word,
            l.use_json_hint
        )));
    }

    for advice in report.cycle_cuts.iter().take(3) {
        lines.push(BriefLine::body(format_cycle_cut_line(advice, sv)));
    }

    if !report.tests.is_empty() {
        let test_items: Vec<String> = report
            .tests
            .iter()
            .map(|t| format!("{} [{}]", t.path, test_match_label(t.match_kind)))
            .collect();
        lines.push(BriefLine::body(format!(
            "{} ({}): {}",
            if sv { "TESTER" } else { "TESTS" },
            report.tests.len(),
            join_capped(&test_items, 3, ", ")
        )));
    }

    if !report.docs.is_empty() {
        let doc_items: Vec<String> = report
            .docs
            .iter()
            .map(|d| format!("{}({})", d.id, d.path))
            .collect();
        lines.push(BriefLine::body(format!(
            "{}: {}",
            l.docs_upper,
            join_capped(&doc_items, 3, ", ")
        )));
    }

    if !report.learnings.is_empty() {
        lines.push(BriefLine::body(format!(
            "{}: {}",
            if sv { "LÄRDOMAR" } else { "LEARNINGS" },
            join_capped(&report.learnings, 4, " | ")
        )));
    }

    if !report.canonical_blocks.is_empty() {
        lines.push(BriefLine::header(format!(
            "{} ({}):",
            if sv { "OFFICIELLA KLOSSAR" } else { "CANONICAL BLOCKS" },
            report.canonical_blocks.len()
        )));
        for cb in report.canonical_blocks.iter().take(4) {
            let rel = match (cb.relation.as_str(), sv) {
                ("owner", true) => "ägare",
                ("owner", false) => "owner",
                (_, true) => "återanvänd",
                (_, false) => "reuse",
            };
            let syms = if cb.owner_symbols.is_empty() {
                String::new()
            } else {
                format!(" ({})", join_capped(&cb.owner_symbols, 3, ","))
            };
            lines.push(BriefLine::body(format!(
                "  {} [{rel}]: {}{syms}",
                cb.id,
                join_capped(&cb.owner_paths, 2, ",")
            )));
        }
        if report.canonical_blocks.len() > 4 {
            lines.push(BriefLine::body(format!(
                "  ... (+{} {})",
                report.canonical_blocks.len() - 4,
                l.more_word
            )));
        }
    }

    if !report.matrix_items.is_empty() {
        lines.push(BriefLine::header(format!("{} ({}):", l.matrix, report.matrix_items.len())));
        for item in report.matrix_items.iter().take(4) {
            let tag = match (item.is_gap, sv) {
                (true, true) => "LUCKA",
                (true, false) => "GAP",
                (false, _) => "OK",
            };
            let test_str = item
                .test
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if sv { "saknar test" } else { "no test" });
            let row_line = compact_line(
                &format!(
                    "[{tag}] {} {}/{}: {} ({test_str})",
                    item.matrix_id, item.row, item.col, item.expect
                ),
                96,
            );
            lines.push(BriefLine::body(format!("  {row_line}")));
        }
        if report.matrix_items.len() > 4 {
            lines.push(BriefLine::body(format!(
                "  ... (+{} {})",
                report.matrix_items.len() - 4,
                l.more_word
            )));
        }
    }

    if !report.own_contracts.is_empty() {
        lines.push(BriefLine::header(format!(
            "{} ({}):",
            if sv { "KONTRAKT" } else { "CONTRACTS" },
            report.own_contracts.len()
        )));
        for c in report.own_contracts.iter().take(3) {
            lines.push(BriefLine::body(format!("  {}", compact_line(c, 72))));
        }
        if report.own_contracts.len() > 3 {
            lines.push(BriefLine::body(format!(
                "  ... (+{} {})",
                report.own_contracts.len() - 3,
                l.more_word
            )));
        }
    }

    if !report.neighbor_contracts.is_empty() {
        lines.push(BriefLine::header(format!("{}:", if sv { "GRANNAR" } else { "NEIGHBORS" })));
        for nbr in report.neighbor_contracts.iter().take(4) {
            let rel = match (nbr.relation.as_str(), sv) {
                ("dependency", true) => "beroende",
                ("dependency", false) => "dep",
                (_, true) => "anropare",
                (_, false) => "caller",
            };
            let compact: Vec<String> = nbr.contracts.iter().take(2).map(|s| compact_line(s, 56)).collect();
            let contracts_str = if compact.is_empty() {
                "-".to_string()
            } else {
                compact.join(" ; ")
            };
            lines.push(BriefLine::body(format!("  {} ({rel}): {contracts_str}", nbr.block_id)));
        }
        if report.neighbor_contracts.len() > 4 {
            lines.push(BriefLine::body(format!(
                "  ... (+{} {})",
                report.neighbor_contracts.len() - 4,
                l.more_word
            )));
        }
    }

    apply_brief_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

struct BriefLine {
    text: String,
    is_header: bool,
}

impl BriefLine {
    fn body(text: String) -> Self {
        Self { text, is_header: false }
    }

    fn header(text: String) -> Self {
        Self { text, is_header: true }
    }
}

fn apply_brief_token_budget(
    lines: &[BriefLine],
    max_tokens: usize,
    hint: &str,
    more: &str,
) -> String {
    let budget = max_tokens.max(1);
    let full = lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if super::estimate_tokens(&full) <= budget {
        return full;
    }

    let mut kept: Vec<&BriefLine> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let remaining = lines.len().saturating_sub(idx + 1);
        let mut candidate: Vec<&str> = kept.iter().map(|l| l.text.as_str()).collect();
        candidate.push(line.text.as_str());
        let trailer = (remaining > 0).then(|| format!("... (+{remaining} {more}; {hint})"));
        if let Some(ref tr) = trailer {
            candidate.push(tr.as_str());
        }
        if super::estimate_tokens(&candidate.join("\n")) <= budget {
            kept.push(line);
        } else {
            break;
        }
    }

    while kept.last().is_some_and(|l| l.is_header) {
        kept.pop();
    }

    while !kept.is_empty() {
        let remaining = lines.len().saturating_sub(kept.len());
        let prefix = kept
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if remaining == 0 {
            return prefix;
        }
        if let Some(fitted) = super::append_fitting_trailer(&prefix, remaining, hint, more, budget)
        {
            return fitted;
        }
        kept.pop();
        while kept.last().is_some_and(|l| l.is_header) {
            kept.pop();
        }
    }

    let plain: Vec<String> = lines.iter().map(|l| l.text.clone()).collect();
    apply_token_budget(&plain, budget, hint, more)
}

fn compact_line(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn format_cycle_cut_line(advice: &CycleCutAdvice, sv: bool) -> String {
    let c = &advice.best_cut;
    let mut flags = vec![
        format!("refs={}", c.ref_count),
        format!("{}={}", if sv { "poäng" } else { "score" }, c.score),
    ];
    if c.has_rule_violation {
        flags.push(if sv { "regelbrott" } else { "violation" }.to_string());
    }
    if c.via_reexport {
        flags.push("via_reexport".to_string());
    }
    if !c.sample_symbols.is_empty() {
        flags.push(format!("sym={}", c.sample_symbols.join(",")));
    }
    format!(
        "{}: {} -> {} ({}) | {}: {}",
        if sv { "CIRKELKLIPP" } else { "CYCLE CUT" },
        c.from,
        c.to,
        flags.join(", "),
        if sv { "cirkel" } else { "cycle" },
        advice.cycle.join(" -> ")
    )
}

fn test_match_label(kind: TestMatchKind) -> &'static str {
    match kind {
        TestMatchKind::MatrixDeclared => "matrix",
        TestMatchKind::ImportMatch => "import",
        TestMatchKind::SymbolMatch => "symbol",
        TestMatchKind::NameMatch => "name",
    }
}
