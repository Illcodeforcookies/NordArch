use super::agent_format_i18n::OutputLang;
use crate::analyzer::{MissionCheckReport, RemediationPlanReport, TaskContextReport};
use crate::schema::{tr, Lang};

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
    let tr_lang: Lang = lang.into();
    let status = if report.ok {
        "OK".to_string()
    } else {
        tr(tr_lang, "cli.mission.blocked", &[])
    };
    let changed = report.changed_files.len().to_string();
    let out_of_scope = report.out_of_scope_files.len().to_string();
    let breaking = report.breaking_contracts.len().to_string();
    let new_red = report.new_red_findings.len().to_string();
    let new_edges = report.new_edges_out.len().to_string();
    let mut lines = vec![tr(
        tr_lang,
        "cli.mission.header",
        &[
            ("id", &report.mission_id),
            ("title", &report.title),
            ("status", &status),
            ("changed", &changed),
            ("out_of_scope", &out_of_scope),
            ("breaking", &breaking),
            ("new_red", &new_red),
            ("new_edges", &new_edges),
        ],
    )];
    if !report.allowed_blocks.is_empty() {
        lines.push(format!(
            "{}: {}",
            tr(tr_lang, "cli.mission.allowed_blocks", &[]),
            join_cap(&report.allowed_blocks, 8, ", ")
        ));
    }
    for path in &report.out_of_scope_files {
        lines.push(format!("{} {path}", tr(tr_lang, "cli.mission.out_of_scope", &[])));
    }
    for item in &report.breaking_contracts {
        lines.push(format!("{} {item}", tr(tr_lang, "cli.mission.breaking", &[])));
    }
    for item in &report.new_red_findings {
        lines.push(format!("{} {item}", tr(tr_lang, "cli.mission.new_red", &[])));
    }
    for edge in &report.new_edges_out {
        lines.push(format!("{} {edge}", tr(tr_lang, "cli.mission.new_edge_out", &[])));
    }
    lines
}

pub(super) fn task_context_lines(report: &TaskContextReport, lang: OutputLang) -> Vec<String> {
    let tr_lang: Lang = lang.into();
    let status = if report.blocks.is_empty() {
        tr(tr_lang, "cli.task.status_none", &[])
    } else if report.confident {
        tr(tr_lang, "cli.task.status_confident", &[])
    } else if report.ambiguous {
        tr(tr_lang, "cli.task.status_ambiguous", &[])
    } else {
        tr(tr_lang, "cli.task.status_low", &[])
    };

    let blocks_n = report.blocks.len().to_string();
    let files_n = report.key_files.len().to_string();
    let docs_n = report.docs.len().to_string();
    let tests_n = report.tests.len().to_string();
    let mut lines = vec![tr(
        tr_lang,
        "cli.task.header",
        &[
            ("query", &report.query),
            ("status", &status),
            ("blocks", &blocks_n),
            ("files", &files_n),
            ("docs", &docs_n),
            ("tests", &tests_n),
        ],
    )];
    if report.ambiguous {
        lines.push(tr(tr_lang, "cli.task.warn_ambiguous", &[]));
    }
    if !report.blocks.is_empty() {
        lines.push(tr(tr_lang, "cli.task.blocks_heading", &[("n", &blocks_n)]));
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
            tr(tr_lang, "cli.task.key_files", &[]),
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
            tr(tr_lang, "cli.task.neighbors", &[]),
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
            tr(tr_lang, "cli.task.docs", &[]),
            join_cap(&doc_items, 4, ", ")
        ));
    }
    if !report.learnings.is_empty() {
        lines.push(format!(
            "{}: {}",
            tr(tr_lang, "cli.task.learnings", &[]),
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
            tr(tr_lang, "cli.task.tests", &[]),
            join_cap(&test_items, 5, ", ")
        ));
    }
    lines
}

pub(super) fn remediation_plan_lines(
    report: &RemediationPlanReport,
    lang: OutputLang,
) -> Vec<String> {
    let tr_lang: Lang = lang.into();
    let sv = lang == OutputLang::Sv;
    let findings_n = report.total_findings.to_string();
    let steps_n = report.steps.len().to_string();
    let mut lines = vec![tr(
        tr_lang,
        "cli.plan.header",
        &[("findings", &findings_n), ("steps", &steps_n)],
    )];
    if report.steps.is_empty() && report.total_findings == 0 {
        lines.push(tr(tr_lang, "cli.plan.empty", &[]));
    }
    let impact_lbl = tr(tr_lang, "cli.plan.impact_label", &[]);
    for s in &report.steps {
        let block_part = s
            .block_id
            .as_deref()
            .map(|b| format!("{b}: "))
            .unwrap_or_default();
        let title = if let Some(key) = &s.title_key {
            let pairs: Vec<(&str, &str)> = s
                .i18n_args
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            tr(tr_lang, key, &pairs)
        } else {
            s.title.clone()
        };
        lines.push(format!(
            "{}. [{}] {block_part}{title} ({impact_lbl}={})",
            s.order, s.kind, s.impact_count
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
