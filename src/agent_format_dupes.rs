use super::agent_format_i18n::OutputLang;
use super::{apply_section_token_budget, to_pretty_json, FormatOptions};
use crate::analyzer::{DupeMatchKind, DupesReport};

pub fn format_dupes(report: &DupesReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let sv = opts.lang == OutputLang::Sv;
    let header = if sv {
        let skipped = if report.allowed_skipped > 0 {
            format!(" · undantagna={}", report.allowed_skipped)
        } else {
            String::new()
        };
        format!(
            "DUBBLETTER {} [{}] | funktioner={} kontrollerade={} träffar={} strict={} (>= {}%/{}%){skipped}",
            report.project,
            report.scope,
            report.scanned_functions,
            report.target_functions,
            report.total_matches,
            report.strict_matches,
            report.threshold_pct,
            report.strict_threshold_pct,
        )
    } else {
        let skipped = if report.allowed_skipped > 0 {
            format!(" · allowed={}", report.allowed_skipped)
        } else {
            String::new()
        };
        format!(
            "DUPES {} [{}] | funcs={} checked={} matches={} strict={} (>= {}%/{}%){skipped}",
            report.project,
            report.scope,
            report.scanned_functions,
            report.target_functions,
            report.total_matches,
            report.strict_matches,
            report.threshold_pct,
            report.strict_threshold_pct,
        )
    };

    if report.pairs.is_empty() {
        let none = if sv {
            "Inga dubblettträffar över tröskelvärdet."
        } else {
            "No duplicate matches above threshold."
        };
        return format!("{header}\n{none}");
    }

    let mut lines = vec![header];
    for p in &report.pairs {
        let kind = match (p.match_kind, sv) {
            (DupeMatchKind::Exact, true) => "exakt",
            (DupeMatchKind::Exact, false) => "exact",
            (DupeMatchKind::Structural, true) => "struktur",
            (DupeMatchKind::Structural, false) => "structural",
            (DupeMatchKind::Hybrid, true) => "hybrid",
            (DupeMatchKind::Hybrid, false) => "hybrid",
        };
        let src_blk = p.source.block_id.as_deref().unwrap_or("-");
        let ex_blk = p.existing.block_id.as_deref().unwrap_or("-");
        let shared = if p.shared_calls.is_empty() {
            String::new()
        } else {
            let preview: Vec<&str> = p.shared_calls.iter().take(4).map(String::as_str).collect();
            if sv {
                format!(" · anrop=[{}]", preview.join(","))
            } else {
                format!(" · calls=[{}]", preview.join(","))
            }
        };
        if sv {
            lines.push(format!(
                "[{}% {kind}] {}:{} {} (kloss: {src_blk}) ≈ befintlig {}:{} {} (kloss: {ex_blk}){shared} · allow: {}",
                p.similarity_pct,
                p.source.path,
                p.source.line,
                p.source.name,
                p.existing.path,
                p.existing.line,
                p.existing.name,
                p.allow_key,
            ));
        } else {
            lines.push(format!(
                "[{}% {kind}] {}:{} {} (block: {src_blk}) ≈ existing {}:{} {} (block: {ex_blk}){shared} · allow: {}",
                p.similarity_pct,
                p.source.path,
                p.source.line,
                p.source.name,
                p.existing.path,
                p.existing.line,
                p.existing.name,
                p.allow_key,
            ));
        }
    }

    let hint = "nordarch dupes --json";
    apply_section_token_budget(&lines, opts.max_tokens, hint, sv)
}
