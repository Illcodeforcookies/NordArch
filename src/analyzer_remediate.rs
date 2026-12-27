use super::analyzer_cycle_cut::compute_cycle_cuts;
use super::analyzer_types::ArchitectureAnalysis;
use crate::schema::CheckFinding;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemediationStep {
    pub order: usize,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    pub title: String,
    pub detail: String,
    pub impact_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    pub prompt_sv: String,
    pub prompt_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemediationPlanReport {
    pub total_findings: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<RemediationStep>,
}

struct RankedStep {
    rank: u8,
    tie_score: usize,
    step: RemediationStep,
}

pub fn compute_remediation_plan(
    analysis: &ArchitectureAnalysis,
    max_steps: usize,
) -> RemediationPlanReport {
    let total_findings = analysis.report.findings.len();
    if max_steps == 0 || (total_findings == 0 && analysis.cycles.is_empty()) {
        return RemediationPlanReport {
            total_findings,
            steps: Vec::new(),
        };
    }

    let caller_counts = count_block_callers(analysis);
    let file_lines: BTreeMap<&str, usize> = analysis
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.lines))
        .collect();

    let mut ranked: Vec<RankedStep> = Vec::new();

    for finding in &analysis.report.findings {
        if finding.rule == "cycle" {
            continue;
        }
        if let Some(item) = step_from_finding(finding, &caller_counts, &file_lines) {
            ranked.push(item);
        }
    }

    if !analysis.spec.rules.allow_cycles {
        for advice in compute_cycle_cuts(analysis) {
            let cut = &advice.best_cut;
            let mut files = vec![cut.from.clone()];
            if cut.to != cut.from {
                files.push(cut.to.clone());
            }
            let syms = if cut.sample_symbols.is_empty() {
                String::new()
            } else {
                format!(" ({})", cut.sample_symbols.join(", "))
            };
            let cycle_str = advice.cycle.join(" -> ");
            let block_id = cut.from_block.clone();
            ranked.push(RankedStep {
                rank: 20,
                tie_score: cut.score,
                step: RemediationStep {
                    order: 0,
                    kind: "cycle_cut".to_string(),
                    block_id,
                    title: format!("Klipp cirkel: {} -> {}", cut.from, cut.to),
                    detail: format!(
                        "Billigaste klipp ({} ref{}) för cirkeln: {cycle_str}",
                        cut.ref_count, syms
                    ),
                    impact_count: cut.ref_count,
                    files,
                    prompt_sv: format!(
                        "Bryt cirkelberoendet {cycle_str} genom att ta bort eller vända kanten {} -> {}{syms} så minsta antal referenser berörs. Lägg till eller kör berörda tester och verifiera med `nordarch check --strict`.",
                        cut.from, cut.to
                    ),
                    prompt_en: format!(
                        "Break the circular dependency {cycle_str} by removing or inverting edge {} -> {}{syms} to minimize affected references. Run relevant tests and verify with `nordarch check --strict`.",
                        cut.from, cut.to
                    ),
                },
            });
        }
    }

    ranked.sort_by(|a, b| {
        (
            a.rank,
            a.tie_score,
            a.step.impact_count,
            &a.step.block_id,
            &a.step.files,
            &a.step.title,
        )
            .cmp(&(
                b.rank,
                b.tie_score,
                b.step.impact_count,
                &b.step.block_id,
                &b.step.files,
                &b.step.title,
            ))
    });

    let steps: Vec<RemediationStep> = ranked
        .into_iter()
        .take(max_steps)
        .enumerate()
        .map(|(idx, mut item)| {
            item.step.order = idx + 1;
            item.step
        })
        .collect();

    RemediationPlanReport {
        total_findings,
        steps,
    }
}

fn count_block_callers(analysis: &ArchitectureAnalysis) -> BTreeMap<&str, usize> {
    let mut callers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for edge in &analysis.block_edges {
        if edge.from != edge.to {
            callers
                .entry(edge.to.as_str())
                .or_default()
                .insert(edge.from.as_str());
        }
    }
    callers.into_iter().map(|(k, v)| (k, v.len())).collect()
}

fn step_from_finding(
    finding: &CheckFinding,
    caller_counts: &BTreeMap<&str, usize>,
    file_lines: &BTreeMap<&str, usize>,
) -> Option<RankedStep> {
    let files: Vec<String> = finding.path.iter().cloned().collect();
    let target = finding
        .path
        .as_deref()
        .or(finding.block_id.as_deref())
        .unwrap_or("-");
    let impact_count = finding
        .block_id
        .as_deref()
        .and_then(|bid| caller_counts.get(bid).copied())
        .unwrap_or(0);

    let (rank, tie_score, kind, title, prompt_sv, prompt_en) = match finding.rule.as_str() {
        "facade_bypass" => (
            10,
            impact_count,
            "facade_bypass",
            format!("Rätta fasadkringgång i {target}"),
            format!(
                "Ändra importen i {target} så den går via målklossens deklarerade fasad i stället för en intern fil ({}). Verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Update the import in {target} to go through the target block's declared facade instead of an internal file ({}). Verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        "zone_dep" => (
            11,
            impact_count,
            "zone_dep",
            format!("Ta bort otillåtet zonberoende i {target}"),
            format!(
                "Ta bort eller abstrahera det otillåtna zonberoendet i {target} ({}). Använd en port/fasad i en tillåten zon och verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Remove or invert the disallowed zone dependency in {target} ({}). Introduce a facade/contract in an allowed zone and verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        "forbid_tag_dep" => (
            12,
            impact_count,
            "forbid_tag_dep",
            format!("Ta bort förbjudet taggberoende i {target}"),
            format!(
                "Rensa det förbjudna taggberoendet i {target} ({}) så ren logik hålls fri från sidoeffekter. Verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Remove the forbidden tag dependency in {target} ({}) so pure logic stays free of side effects. Verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        "unsafe_sql" => (
            30,
            impact_count,
            "unsafe_sql",
            format!("Parametrisera SQL i {target}"),
            format!(
                "Ersätt osäker SQL-sammansättning i {target} ({}) med parametriserade frågor (@param / $1). Verifiera med tester och `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Replace unsafe SQL string assembly in {target} ({}) with parameterized queries (@param / $1). Verify with tests and `nordarch check --strict`.",
                finding.message
            ),
        ),
        "sql_boundary" => (
            31,
            impact_count,
            "sql_boundary",
            format!("Flytta SQL-åtkomst ur {target}"),
            format!(
                "Flytta databas-/SQL-koden i {target} ({}) till ett tillåtet lagringslager. Verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Move database/SQL access out of {target} ({}) into an allowed storage layer. Verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        "pure_global_state" => (
            32,
            impact_count,
            "pure_global_state",
            format!("Ta bort dolt globalt tillstånd i {target}"),
            format!(
                "Skicka in tillståndet som explicit parameter/returvärde i {target} i stället för globalt/delat tillstånd ({}). Verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Pass state explicitly as parameters/return values in {target} instead of hidden global/shared state ({}). Verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        "pure_env_state" => (
            33,
            impact_count,
            "pure_env_state",
            format!("Injicera klocka/slump/miljö i {target}"),
            format!(
                "Flytta klocka, slump eller miljövariabler ut ur den rena filen {target} ({}) och skicka in värden explicit. Verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Move clock, random, or environment access out of pure file {target} ({}) and inject values explicitly. Verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        "file_lines_limit" => {
            let lines = finding
                .path
                .as_deref()
                .and_then(|p| file_lines.get(p).copied())
                .unwrap_or(usize::MAX);
            (
                40,
                lines,
                "file_lines_limit",
                format!("Dela upp lång fil {target}"),
                format!(
                    "Dela upp {target} ({}) i mindre sammanhållna delmoduler inom samma kloss utan att ändra publikt beteende. Verifiera med tester och `nordarch check --strict`.",
                    finding.message
                ),
                format!(
                    "Split {target} ({}) into smaller cohesive submodules within the same block without changing public behavior. Verify with tests and `nordarch check --strict`.",
                    finding.message
                ),
            )
        }
        "rejected_drift" => (
            50,
            impact_count,
            "rejected_drift",
            format!("Ta bort avslagen drift-fil {target}"),
            format!(
                "Ta bort den avslagna drift-filen {target} ({}) eller godkänn den explicit till rätt kloss i docs/arch.json. Verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Remove rejected drift file {target} ({}) or explicitly approve it into the right block in docs/arch.json. Verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        "unmapped_file" => (
            51,
            impact_count,
            "unmapped_file",
            format!("Placera okopplad fil {target} i rätt kloss"),
            format!(
                "Klassificera {target} ({}) genom att koppla den till rätt byggkloss i docs/arch.json, lägga till i exclude_paths eller ta bort om den är oanvänd. Verifiera med `nordarch check --strict`.",
                finding.message
            ),
            format!(
                "Classify {target} ({}) by mapping it to the right block in docs/arch.json, adding it to exclude_paths, or deleting it if unused. Verify with `nordarch check --strict`.",
                finding.message
            ),
        ),
        _ => return None,
    };

    Some(RankedStep {
        rank,
        tie_score,
        step: RemediationStep {
            order: 0,
            kind: kind.to_string(),
            block_id: finding.block_id.clone(),
            title,
            detail: finding.message.clone(),
            impact_count,
            files,
            prompt_sv,
            prompt_en,
        },
    })
}
