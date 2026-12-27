use super::agent_format_i18n::OutputLang;
use crate::analyzer::{MissionCheckReport, RemediationPlanReport, TaskContextReport};

fn short_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn join_cap(items: &[String], limit: usize, sep: &str) -> String {
    if items.len() <= limit {
        return items.join(sep);
    }
    let shown: Vec<&str> = items.iter().take(limit).map(String::as_str).collect();
    format!("{}{sep}(+{})", shown.join(sep), items.len() - limit)
}

pub(super) fn mission_check_lines(report: &MissionCheckReport, lang: OutputLang) -> Vec<String> {
    let sv = lang == OutputLang::Sv;
    let status = match (report.ok, sv) {
        (true, _) => "OK",
        (false, true) => "STOPP",
        (false, false) => "BLOCKED",
    };
    let header = if sv {
        format!(
            "UPPDRAG {} ({}): {status} | ändrade={} utanför={} brytande={} +R={} +pil_ut={}",
            report.mission_id,
            report.title,
            report.changed_files.len(),
            report.out_of_scope_files.len(),
            report.breaking_contracts.len(),
            report.new_red_findings.len(),
            report.new_edges_out.len()
        )
    } else {
        format!(
            "MISSION {} ({}): {status} | changed={} out_of_scope={} breaking={} +R={} +edges_out={}",
            report.mission_id,
            report.title,
            report.changed_files.len(),
            report.out_of_scope_files.len(),
            report.breaking_contracts.len(),
            report.new_red_findings.len(),
            report.new_edges_out.len()
        )
    };
    let mut lines = vec![header];
    if !report.allowed_blocks.is_empty() {
        lines.push(format!(
            "{}: {}",
            if sv { "TILLÅTNA KLOSSAR" } else { "ALLOWED BLOCKS" },
            join_cap(&report.allowed_blocks, 8, ", ")
        ));
    }
    for path in &report.out_of_scope_files {
        lines.push(format!(
            "{} {path}",
            if sv { "UTANFÖR:" } else { "OUT_OF_SCOPE:" }
        ));
    }
    for item in &report.breaking_contracts {
        lines.push(format!(
            "{} {item}",
            if sv { "BRYTANDE:" } else { "BREAKING:" }
        ));
    }
    for item in &report.new_red_findings {
        lines.push(format!("{} {item}", if sv { "+RÖD:" } else { "+RED:" }));
    }
    for edge in &report.new_edges_out {
        lines.push(format!(
            "{} {edge}",
            if sv { "+PIL_UT:" } else { "+EDGE_OUT:" }
        ));
    }
    lines
}

pub(super) fn task_context_lines(report: &TaskContextReport, lang: OutputLang) -> Vec<String> {
    let sv = lang == OutputLang::Sv;
    let status = if report.blocks.is_empty() {
        if sv { "INGEN TRÄFF" } else { "NO MATCH" }
    } else if report.confident {
        if sv { "SÄKER" } else { "CONFIDENT" }
    } else if report.ambiguous {
        if sv { "OSÄKER" } else { "AMBIGUOUS" }
    } else if sv {
        "LÅG"
    } else {
        "LOW"
    };

    let header = if sv {
        format!(
            "UPPGIFT \"{}\": {status} | klossar={} filer={} dok={} tester={}",
            report.query,
            report.blocks.len(),
            report.key_files.len(),
            report.docs.len(),
            report.tests.len()
        )
    } else {
        format!(
            "TASK \"{}\": {status} | blocks={} files={} docs={} tests={}",
            report.query,
            report.blocks.len(),
            report.key_files.len(),
            report.docs.len(),
            report.tests.len()
        )
    };
    let mut lines = vec![header];
    if report.ambiguous {
        lines.push(if sv {
            "VARNING: Svag eller jämn träff — gissa inte, förtydliga sökningen eller välj kloss.".to_string()
        } else {
            "WARN: Weak or tied match — do not guess, narrow the query or pick a block.".to_string()
        });
    }
    if !report.blocks.is_empty() {
        lines.push(if sv {
            format!("KLOSSAR ({}):", report.blocks.len())
        } else {
            format!("BLOCKS ({}):", report.blocks.len())
        });
        for b in &report.blocks {
            let reasons = if b.reasons.is_empty() {
                String::new()
            } else {
                format!(" [{}]", join_cap(&b.reasons, 4, ", "))
            };
            lines.push(format!(
                "- {} (p={}, L{} {}){reasons}",
                b.block_id, b.score, b.layer, b.zone_id
            ));
        }
    }
    if !report.key_files.is_empty() {
        let short_files: Vec<String> = report
            .key_files
            .iter()
            .map(|p| short_name(p).to_string())
            .collect();
        lines.push(format!(
            "{}: {}",
            if sv { "NYCKELFILER" } else { "KEY FILES" },
            join_cap(&short_files, 6, ", ")
        ));
    }
    if !report.neighbor_contracts.is_empty() {
        let names: Vec<String> = report
            .neighbor_contracts
            .iter()
            .map(|n| format!("{}({})", n.block_id, n.contracts.len()))
            .collect();
        lines.push(format!(
            "{}: {}",
            if sv { "GRANNKONTRAKT" } else { "NEIGHBORS" },
            join_cap(&names, 6, ", ")
        ));
    }
    if !report.docs.is_empty() {
        let doc_items: Vec<String> = report
            .docs
            .iter()
            .map(|d| format!("{}({})", d.id, short_name(&d.path)))
            .collect();
        lines.push(format!(
            "{}: {}",
            if sv { "DOKUMENT" } else { "DOCS" },
            join_cap(&doc_items, 4, ", ")
        ));
    }
    if !report.learnings.is_empty() {
        lines.push(format!(
            "{}: {}",
            if sv { "LÄRDOMAR" } else { "LEARNINGS" },
            report.learnings.len()
        ));
    }
    if !report.tests.is_empty() {
        let test_items: Vec<String> = report
            .tests
            .iter()
            .map(|t| short_name(&t.path).to_string())
            .collect();
        lines.push(format!(
            "{}: {}",
            if sv { "TESTER" } else { "TESTS" },
            join_cap(&test_items, 5, ", ")
        ));
    }
    lines
}

pub(super) fn remediation_plan_lines(
    report: &RemediationPlanReport,
    lang: OutputLang,
) -> Vec<String> {
    let sv = lang == OutputLang::Sv;
    let header = if sv {
        format!(
            "ÅTGÄRDSPLAN: {} fynd · {} steg (minsta sprängradie först)",
            report.total_findings,
            report.steps.len()
        )
    } else {
        format!(
            "REMEDIATION PLAN: {} findings · {} steps (smallest blast radius first)",
            report.total_findings,
            report.steps.len()
        )
    };
    let mut lines = vec![header];
    if report.steps.is_empty() && report.total_findings == 0 {
        lines.push(if sv {
            "OK: Inga arkitekturfynd att åtgärda.".to_string()
        } else {
            "OK: No architecture findings to remediate.".to_string()
        });
    }
    for s in &report.steps {
        let block_part = s
            .block_id
            .as_deref()
            .map(|b| format!("{b}: "))
            .unwrap_or_default();
        let impact_lbl = if sv { "påverkan" } else { "impact" };
        lines.push(format!(
            "{}. [{}] {block_part}{} ({impact_lbl}={})",
            s.order, s.kind, s.title, s.impact_count
        ));
        if !s.files.is_empty() {
            let short: Vec<String> = s
                .files
                .iter()
                .map(|p| short_name(p).to_string())
                .collect();
            lines.push(format!("   {}", join_cap(&short, 4, ", ")));
        }
        let prompt = if sv { &s.prompt_sv } else { &s.prompt_en };
        if !prompt.is_empty() {
            lines.push(format!("   -> {prompt}"));
        }
    }
    lines
}
