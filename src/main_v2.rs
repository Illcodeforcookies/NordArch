use crate::main_args::CliFlags;
use nordarch::agent_format::{
    format_dataflow, format_mission_check, format_remediation_plan, format_split,
    format_task_context, format_whatif, FormatOptions, OutputLang,
};
use nordarch::analyzer::{
    compute_block_split, compute_dataflow_report, compute_remediation_plan, compute_review_report,
    compute_task_context, evaluate_architecture_with_docs, evaluate_mission_check, simulate_whatif,
    ArchitectureAnalysis, WhatIfOp,
};
use nordarch::schema::{slugify_mission_id, MissionSpec, ObservedTestFile};
use nordarch::storage::{
    clear_mission_file, collect_git_changed_files, is_git_repo, load_arch_spec_in_root,
    load_block_learnings, load_git_baseline_cached_with_canonical, load_mission_spec,
    load_or_scan_project, resolve_default_base_ref, write_mission_atomic,
};
use std::path::Path;

pub(crate) fn run_mission_command(
    args: &[String],
    project_root: &Path,
    arch_path: &Path,
    cache_path: Option<&Path>,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let sub = args.first().map(String::as_str).unwrap_or("show");
    match sub {
        "start" => {
            if args.len() > 1 {
                return Err("Fel antal argument för `mission start`.".to_string());
            }
            let title = flags
                .title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Ange --title \"...\" för `mission start`.".to_string())?;
            let allowed_blocks = split_csv(flags.blocks.as_deref());
            let allowed_paths = split_csv(flags.paths.as_deref());
            if allowed_blocks.is_empty() && allowed_paths.is_empty() {
                return Err("Ange --blocks a,b och/eller --paths p1,p2.".to_string());
            }
            let id = slugify_mission_id(title);
            let spec = MissionSpec {
                schema_version: 1,
                id,
                title: title.to_string(),
                allowed_blocks,
                allowed_paths,
                forbid_breaking_contracts: !flags.allow_breaking,
                forbid_new_red: !flags.allow_new_red,
                forbid_new_edges_out: flags.forbid_new_edges_out,
                base_ref: flags
                    .base
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
            };
            let path = write_mission_atomic(project_root, &spec).map_err(|e| e.to_string())?;
            if fmt_opts.json {
                let body = serde_json::json!({
                    "saved": true,
                    "path": path.to_string_lossy(),
                    "mission": spec.normalized(),
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".to_string())
                );
            } else if fmt_opts.lang == OutputLang::Sv {
                println!(
                    "OK UPPDRAG STARTAT [{}] '{}' -> {}",
                    spec.id,
                    spec.title,
                    path.display()
                );
            } else {
                println!(
                    "OK MISSION START [{}] '{}' -> {}",
                    spec.id,
                    spec.title,
                    path.display()
                );
            }
            Ok(0)
        }
        "show" => {
            if args.len() > 1 {
                return Err("Fel antal argument för `mission show`.".to_string());
            }
            let mission = load_mission_spec(project_root).map_err(|e| e.to_string())?;
            if fmt_opts.json {
                let body = serde_json::json!({
                    "active": mission.is_some(),
                    "mission": mission,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".to_string())
                );
            } else if let Some(m) = mission {
                let blocks = if m.allowed_blocks.is_empty() {
                    "-".to_string()
                } else {
                    m.allowed_blocks.join(",")
                };
                if fmt_opts.lang == OutputLang::Sv {
                    println!("UPPDRAG [{}] '{}' | klossar=[{}]", m.id, m.title, blocks);
                } else {
                    println!("MISSION [{}] '{}' | blocks=[{}]", m.id, m.title, blocks);
                }
            } else if fmt_opts.lang == OutputLang::Sv {
                println!("INGET AKTIVT UPPDRAG");
            } else {
                println!("NO ACTIVE MISSION");
            }
            Ok(0)
        }
        "clear" => {
            if args.len() > 1 {
                return Err("Fel antal argument för `mission clear`.".to_string());
            }
            let cleared = clear_mission_file(project_root).map_err(|e| e.to_string())?;
            if fmt_opts.json {
                println!("{}", serde_json::json!({ "cleared": cleared }));
            } else if fmt_opts.lang == OutputLang::Sv {
                println!(
                    "{}",
                    if cleared {
                        "OK UPPDRAG RENSAT"
                    } else {
                        "INGET UPPDRAG ATT RENSA"
                    }
                );
            } else {
                println!(
                    "{}",
                    if cleared {
                        "OK MISSION CLEARED"
                    } else {
                        "NO MISSION TO CLEAR"
                    }
                );
            }
            Ok(0)
        }
        "check" => {
            if args.len() > 1 {
                return Err("Fel antal argument för `mission check`.".to_string());
            }
            let Some(mission) = load_mission_spec(project_root).map_err(|e| e.to_string())? else {
                return Err(if fmt_opts.lang == OutputLang::Sv {
                    "Inget aktivt uppdrag hittades (.nordarch/mission.json saknas).".to_string()
                } else {
                    "No active mission found (.nordarch/mission.json is missing).".to_string()
                });
            };
            let cur_spec =
                load_arch_spec_in_root(project_root, arch_path).map_err(|e| e.to_string())?;
            let cur_snap = load_or_scan_project(project_root, &cur_spec, cache_path)
                .map_err(|e| e.to_string())?;
            let cur_eval = evaluate_architecture_with_docs(
                &cur_spec,
                &cur_snap.files,
                &cur_snap.docs,
                flags.strict,
            )
            .map_err(|e| e.to_string())?;
            let effective_base = flags.base.as_deref().or(mission.base_ref.as_deref());
            let changed = collect_git_changed_files(project_root, effective_base)
                .map_err(|e| e.to_string())?;
            let review = if is_git_repo(project_root) {
                let base_ref = match effective_base {
                    Some(r) => Some(r.to_string()),
                    None => resolve_default_base_ref(project_root).ok(),
                };
                let git_cache_dir = if flags.root.is_none() && cache_path.is_some() {
                    Some(project_root.join(".nordarch").join("git_cache"))
                } else {
                    None
                };
                if let Some(br) = base_ref {
                    load_git_baseline_cached_with_canonical(
                        project_root,
                        arch_path,
                        &br,
                        &cur_spec.canonical_blocks,
                        git_cache_dir.as_deref(),
                    )
                    .ok()
                    .and_then(|(resolved_ref, base_spec, base_snap)| {
                        evaluate_architecture_with_docs(
                            &base_spec,
                            &base_snap.files,
                            &base_snap.docs,
                            flags.strict,
                        )
                        .ok()
                        .map(|base_eval| {
                            compute_review_report(
                                &resolved_ref,
                                &base_eval,
                                &cur_eval,
                                &cur_snap.test_files,
                            )
                        })
                    })
                } else {
                    None
                }
            } else {
                None
            };
            let report = evaluate_mission_check(&mission, &cur_eval, &changed, review.as_ref());
            println!("{}", format_mission_check(&report, fmt_opts));
            Ok(if report.verdict == "blocked" { 1 } else { 0 })
        }
        other => Err(format!(
            "Okänt underkommando för `mission`: '{other}'. Använd start|show|check|clear."
        )),
    }
}

pub(crate) fn run_task(
    project_root: &Path,
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    query: &str,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let learnings = load_block_learnings(project_root, &analysis.spec);
    let max_blocks = flags.limit.unwrap_or(5);
    let report = compute_task_context(analysis, test_files, &learnings, query, max_blocks);
    println!("{}", format_task_context(&report, fmt_opts));
    Ok(0)
}

pub(crate) fn run_plan(
    analysis: &ArchitectureAnalysis,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let max_steps = flags.limit.unwrap_or(5);
    let report = compute_remediation_plan(analysis, max_steps);
    println!("{}", format_remediation_plan(&report, fmt_opts));
    Ok(0)
}

pub(crate) fn run_whatif(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    args: &[String],
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let op = match args {
        [kind, block, to_zone] if kind == "move" => WhatIfOp::MoveBlock {
            block: block.clone(),
            to_zone: to_zone.clone(),
        },
        [kind, from, to] if kind == "edge" => WhatIfOp::AddEdge {
            from: from.clone(),
            to: to.clone(),
        },
        _ => {
            return Err(
                "Använd: `nordarch whatif move <kloss> <zon>` eller `nordarch whatif edge <från> <till>`."
                    .to_string(),
            );
        }
    };
    let report = simulate_whatif(analysis, test_files, &op).map_err(|e| e.to_string())?;
    println!("{}", format_whatif(&report, fmt_opts));
    Ok(0)
}

pub(crate) fn run_split(
    analysis: &ArchitectureAnalysis,
    block_id: &str,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let groups = flags.groups.unwrap_or(2);
    let report = compute_block_split(analysis, block_id, groups).map_err(|e| e.to_string())?;
    println!("{}", format_split(&report, fmt_opts));
    Ok(0)
}

pub(crate) fn run_dataflow(
    analysis: &ArchitectureAnalysis,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let report = compute_dataflow_report(analysis);
    println!("{}", format_dataflow(&report, fmt_opts));
    Ok(0)
}

fn split_csv(raw: Option<&str>) -> Vec<String> {
    raw.map(|s| {
        s.split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .collect()
    })
    .unwrap_or_default()
}
