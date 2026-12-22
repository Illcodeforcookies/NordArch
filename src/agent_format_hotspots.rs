use super::{apply_section_token_budget, to_pretty_json, FormatOptions, OutputLang};
use crate::analyzer::{HotspotScoringMode, HotspotsReport, RiskLevel};

fn localize_reason(code: &str, sv: bool) -> &str {
    match (code, sv) {
        ("high_heat", true) => "hög ändringstakt",
        ("high_heat", false) => "high heat",
        ("wide_blast_radius", true) => "stor sprängradie",
        ("wide_blast_radius", false) => "wide blast radius",
        ("large_block", true) => "stor kloss",
        ("large_block", false) => "large block",
        ("near_line_limit", true) => "nära radtak",
        ("near_line_limit", false) => "near line limit",
        ("no_tests", true) => "saknar tester",
        ("no_tests", false) => "no tests",
        ("weak_test_coverage", true) => "svag testtäckning",
        ("weak_test_coverage", false) => "weak test coverage",
        ("has_findings", true) => "har fynd",
        ("has_findings", false) => "has findings",
        (other, _) => other,
    }
}

fn risk_label(level: RiskLevel, sv: bool) -> &'static str {
    match (level, sv) {
        (RiskLevel::High, true) => "HÖG",
        (RiskLevel::High, false) => "HIGH",
        (RiskLevel::Medium, true) => "MEDEL",
        (RiskLevel::Medium, false) => "MEDIUM",
        (RiskLevel::Low, true) => "LÅG",
        (RiskLevel::Low, false) => "LOW",
    }
}

pub fn format_hotspots(report: &HotspotsReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let sv = opts.lang == OutputLang::Sv;
    let scope = match &report.zone_filter {
        Some(zf) if sv => format!(" [zon={zf}]"),
        Some(zf) => format!(" [zone={zf}]"),
        None => String::new(),
    };
    let mode = match (report.scoring_mode, sv) {
        (HotspotScoringMode::Combined, true) => "kombinerad",
        (HotspotScoringMode::Combined, false) => "combined",
        (HotspotScoringMode::Structural, true) => "strukturell",
        (HotspotScoringMode::Structural, false) => "structural",
    };

    let header = if sv {
        format!(
            "RISKRADAR {} ({}d){scope} [{mode}] | hög={} medel={} visade={}/{}",
            report.project,
            report.window_days,
            report.high_risk_count,
            report.medium_risk_count,
            report.blocks.len(),
            report.total_scored_blocks
        )
    } else {
        format!(
            "HOTSPOTS {} ({}d){scope} [{mode}] | high={} medium={} shown={}/{}",
            report.project,
            report.window_days,
            report.high_risk_count,
            report.medium_risk_count,
            report.blocks.len(),
            report.total_scored_blocks
        )
    };

    let mut lines = vec![header];
    if report.scoring_mode == HotspotScoringMode::Structural {
        lines.push(if !report.git_available {
            if sv {
                "OBS: Git saknas — visar strukturell risk (sprängradie, storlek, tester)."
                    .to_string()
            } else {
                "NOTE: Git unavailable — showing structural risk (blast radius, size, tests)."
                    .to_string()
            }
        } else if sv {
            "OBS: 0 analyserade commits — visar strukturell risk (sprängradie, storlek, tester)."
                .to_string()
        } else {
            "NOTE: 0 analyzed commits — showing structural risk (blast radius, size, tests)."
                .to_string()
        });
    }

    if report.blocks.is_empty() {
        lines.push(if sv {
            "Inga aktiva klossar med filer att poängsätta.".to_string()
        } else {
            "No active blocks with files to score.".to_string()
        });
        return apply_section_token_budget(&lines, opts.max_tokens, "nordarch hotspots --json", sv);
    }

    for b in &report.blocks {
        let level = risk_label(b.risk_level, sv);
        let reasons_suffix = if b.reasons.is_empty() {
            String::new()
        } else {
            let localized: Vec<&str> = b
                .reasons
                .iter()
                .map(|r| localize_reason(r, sv))
                .collect();
            format!(" | {}", localized.join(", "))
        };
        lines.push(format!(
            "- {} [{}] {}/100 ({level}) | {}c · {}b · {}L · {}t{reasons_suffix}",
            b.block_id,
            b.zone_id,
            b.risk_score,
            b.commits,
            b.blast_blocks,
            b.total_lines,
            b.test_file_count
        ));
    }

    apply_section_token_budget(&lines, opts.max_tokens, "nordarch hotspots --json", sv)
}
