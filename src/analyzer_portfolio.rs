use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{ArchSpec, PortfolioProjectCard, Severity};
use std::collections::BTreeMap;

pub fn build_portfolio_project_card_from_analysis(
    name: &str,
    root: &str,
    is_current: bool,
    spec: &ArchSpec,
    analysis: Option<Result<&ArchitectureAnalysis, &AnalyzerError>>,
    pending_proposals: usize,
    active_mission: Option<String>,
) -> PortfolioProjectCard {
    let display_name = resolve_display_name(name, spec, root);
    let mission = clean_opt_text(active_mission);

    match analysis {
        None => PortfolioProjectCard {
            name: display_name,
            root: root.to_string(),
            is_current,
            health: "unknown".to_string(),
            red_count: 0,
            yellow_count: 0,
            block_count: spec.blocks.len(),
            file_count: 0,
            pending_proposals,
            cached: false,
            top_risk_block: None,
            active_mission: mission,
            error: None,
        },
        Some(Err(err)) => PortfolioProjectCard {
            name: display_name,
            root: root.to_string(),
            is_current,
            health: "unknown".to_string(),
            red_count: 0,
            yellow_count: 0,
            block_count: spec.blocks.len(),
            file_count: 0,
            pending_proposals,
            cached: false,
            top_risk_block: None,
            active_mission: mission,
            error: Some(err.message.clone()),
        },
        Some(Ok(evaluated)) => {
            let red_count = evaluated.report.red_count;
            let yellow_count = evaluated.report.yellow_count;
            let health = if red_count > 0 {
                "red"
            } else if yellow_count > 0 {
                "yellow"
            } else {
                "green"
            };
            PortfolioProjectCard {
                name: display_name,
                root: root.to_string(),
                is_current,
                health: health.to_string(),
                red_count,
                yellow_count,
                block_count: evaluated.report.block_count,
                file_count: evaluated.report.file_count,
                pending_proposals,
                cached: true,
                top_risk_block: select_top_risk_block(evaluated),
                active_mission: mission,
                error: None,
            }
        }
    }
}

fn select_top_risk_block(analysis: &ArchitectureAnalysis) -> Option<String> {
    let mut stats: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    for b in &analysis.spec.blocks {
        stats.insert(b.id.as_str(), (0, 0, 0));
    }
    for f in &analysis.files {
        if let Some(bid) = f.block_id.as_deref() {
            stats.entry(bid).or_default().2 += 1;
        }
    }
    for finding in &analysis.report.findings {
        let Some(bid) = finding.block_id.as_deref() else {
            continue;
        };
        let entry = stats.entry(bid).or_default();
        match finding.severity {
            Severity::Red => entry.0 += 1,
            Severity::Yellow => entry.1 += 1,
            Severity::Info => {}
        }
    }

    stats
        .into_iter()
        .filter(|(_, (red, yellow, _))| *red > 0 || *yellow > 0)
        .max_by(|(id_a, (r_a, y_a, f_a)), (id_b, (r_b, y_b, f_b))| {
            r_a.cmp(r_b)
                .then_with(|| y_a.cmp(y_b))
                .then_with(|| f_a.cmp(f_b))
                .then_with(|| id_b.cmp(id_a))
        })
        .map(|(bid, _)| bid.to_string())
}

fn resolve_display_name(name: &str, spec: &ArchSpec, root: &str) -> String {
    let trimmed = name.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    let project = spec.meta.project.trim();
    if !project.is_empty() {
        return project.to_string();
    }
    root.to_string()
}

fn clean_opt_text(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
