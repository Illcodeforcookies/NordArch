use nordarch::agent_format::{
    format_api, format_brief, format_check_with_cuts, format_cleanup, format_diff,
    format_edge_detail, format_find, format_flow, format_focus, format_heat, format_impact,
    format_init, format_matrix, format_overview, format_path, format_refs, format_setup,
    format_trend, FormatOptions, OutputLang, DEFAULT_BRIEF_MAX_TOKENS,
};
use nordarch::analyzer::{
    attach_brief_learnings, attach_focus_tests, build_trend_report, check_path, compute_api_report,
    compute_arch_diff, compute_brief_report, compute_cleanup_report, compute_cycle_cuts,
    compute_edge_detail, compute_flow_report, compute_focus, compute_heat_report, compute_impact,
    compute_matrix_report, compute_overview, compute_refs_report, compute_ui_model,
    evaluate_architecture_full, evaluate_architecture_with_docs, find_matches,
    generate_initial_arch, plan_project_setup, render_ui_model_svg, DEFAULT_HEAT_DAYS,
    DEFAULT_MIN_SHARED_COMMITS,
};
use nordarch::local_server::{serve_ui, UiServerConfig};
use nordarch::schema::{is_valid_theme_name, Severity};
use nordarch::storage::{
    apply_setup_plan, collect_git_heat_commits, collect_git_trend_points, default_user_prefs_path,
    discover_init_inputs, inspect_setup_state, load_arch_spec_in_root, load_block_learnings,
    load_git_baseline, load_layout_spec, load_or_scan_project, resolve_default_base_ref,
    write_arch_atomic,
};
use std::env;
use std::path::{Path, PathBuf};
use std::process;

mod main_args;
mod main_help;
mod main_write;

use main_args::{parse_args, CliFlags};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        main_help::print_help(OutputLang::Sv);
        return;
    }
    if args.len() == 1 && (args[0] == "--version" || args[0] == "-V") {
        println!("nordarch {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        let help_lang = args
            .windows(2)
            .find(|w| w[0] == "--lang")
            .and_then(|w| OutputLang::from_flag(&w[1]).ok())
            .unwrap_or(OutputLang::Sv);
        main_help::print_help(help_lang);
        return;
    }

    let is_write_cmd = matches!(args[0].as_str(), "block" | "drift" | "proposal" | "exclude")
        || (args[0] == "matrix" && args.get(1).map(String::as_str) == Some("set"))
        || (args[0] == "cleanup"
            && matches!(args.get(1).map(String::as_str), Some("allow" | "restore")));
    if is_write_cmd {
        match main_write::run_write_command(&args) {
            Ok(code) => {
                if code != 0 {
                    process::exit(code);
                }
            }
            Err(msg) => {
                eprintln!("Fel: {msg}");
                process::exit(2);
            }
        }
        return;
    }

    match run_cli(&args) {
        Ok(code) => {
            if code != 0 {
                process::exit(code);
            }
        }
        Err(msg) => {
            eprintln!("Fel: {msg}");
            process::exit(2);
        }
    }
}

fn resolve_cache_path(project_root: &Path, flags: &CliFlags) -> Option<PathBuf> {
    if flags.no_cache {
        return None;
    }
    if let Some(custom) = &flags.cache {
        return Some(custom.clone());
    }
    // Skriv aldrig .nordarch/ i en extern målmapp när --root angivits utan --cache.
    if flags.root.is_some() {
        return None;
    }
    Some(project_root.join(".nordarch").join("observed.json"))
}

enum CommandKind {
    Init,
    Setup,
    Check,
    Overview,
    Find(String),
    Focus(String),
    Brief(String),
    Api(String),
    Refs(String),
    Cleanup(Option<String>),
    Impact(String),
    Path(String, String),
    Why(String, String),
    Flow(Option<String>),
    Matrix(Option<String>),
    Diff,
    Heat,
    Trend,
    Export,
    Ui,
}

fn parse_command(cmd: &str, rest: &[String]) -> Result<CommandKind, String> {
    match cmd {
        "init" => {
            ensure_arg_count(rest, 0, "init")?;
            Ok(CommandKind::Init)
        }
        "setup" => {
            ensure_arg_count(rest, 0, "setup")?;
            Ok(CommandKind::Setup)
        }
        "check" => {
            ensure_arg_count(rest, 0, "check")?;
            Ok(CommandKind::Check)
        }
        "overview" => {
            ensure_arg_count(rest, 0, "overview")?;
            Ok(CommandKind::Overview)
        }
        "find" => {
            ensure_arg_count(rest, 1, "find <ord>")?;
            Ok(CommandKind::Find(rest[0].clone()))
        }
        "focus" => {
            ensure_arg_count(rest, 1, "focus <kloss|fil>")?;
            Ok(CommandKind::Focus(rest[0].clone()))
        }
        "brief" => {
            ensure_arg_count(rest, 1, "brief <kloss|fil>")?;
            Ok(CommandKind::Brief(rest[0].clone()))
        }
        "api" => {
            ensure_arg_count(rest, 1, "api <kloss|fil>")?;
            Ok(CommandKind::Api(rest[0].clone()))
        }
        "refs" => {
            ensure_arg_count(rest, 1, "refs <symbol>")?;
            Ok(CommandKind::Refs(rest[0].clone()))
        }
        "cleanup" => {
            if rest.len() > 1 {
                return Err("Fel antal argument för `cleanup [kloss]`.".to_string());
            }
            Ok(CommandKind::Cleanup(rest.first().cloned()))
        }
        "impact" => {
            ensure_arg_count(rest, 1, "impact <kloss|fil>")?;
            Ok(CommandKind::Impact(rest[0].clone()))
        }
        "path" => {
            ensure_arg_count(rest, 2, "path <A> <B>")?;
            Ok(CommandKind::Path(rest[0].clone(), rest[1].clone()))
        }
        "why" => {
            ensure_arg_count(rest, 2, "why <A> <B>")?;
            Ok(CommandKind::Why(rest[0].clone(), rest[1].clone()))
        }
        "flow" => {
            if rest.len() > 1 {
                return Err("Fel antal argument för `flow [id]`.".to_string());
            }
            Ok(CommandKind::Flow(rest.first().cloned()))
        }
        "matrix" => {
            if rest.len() > 1 {
                return Err("Fel antal argument för `matrix [id|kloss]`.".to_string());
            }
            Ok(CommandKind::Matrix(rest.first().cloned()))
        }
        "diff" => {
            ensure_arg_count(rest, 0, "diff")?;
            Ok(CommandKind::Diff)
        }
        "heat" => {
            ensure_arg_count(rest, 0, "heat")?;
            Ok(CommandKind::Heat)
        }
        "trend" => {
            ensure_arg_count(rest, 0, "trend")?;
            Ok(CommandKind::Trend)
        }
        "export" => {
            ensure_arg_count(rest, 0, "export")?;
            Ok(CommandKind::Export)
        }
        "ui" => {
            ensure_arg_count(rest, 0, "ui")?;
            Ok(CommandKind::Ui)
        }
        _ => Err(format!(
            "Okänt kommando: '{cmd}'. Kör `nordarch --help`."
        )),
    }
}

fn run_cli(args: &[String]) -> Result<i32, String> {
    let (cmd_name, rest, flags) = parse_args(args)?;
    let cmd = parse_command(&cmd_name, &rest)?;

    let project_root = flags
        .root
        .clone()
        .unwrap_or_else(|| PathBuf::from("."));
    let arch_path = flags
        .arch
        .clone()
        .unwrap_or_else(|| project_root.join("docs").join("arch.json"));
    let cache_path = resolve_cache_path(&project_root, &flags);

    if matches!(cmd, CommandKind::Ui) {
        let default_layout = project_root.join("docs").join("arch.layout.json");
        let (layout_read_path, layout_write_path) = if let Some(custom) = &flags.layout {
            (Some(custom.clone()), Some(custom.clone()))
        } else if flags.root.is_some() {
            // Skriv aldrig arch.layout.json i en extern målmapp när --root angivits utan --layout.
            (Some(default_layout), None)
        } else {
            (Some(default_layout.clone()), Some(default_layout))
        };
        let proposals_dir = Some(project_root.join(".nordarch").join("proposals"));
        serve_ui(
            UiServerConfig {
                project_root,
                arch_path,
                cache_path,
                layout_read_path,
                layout_write_path,
                proposals_dir,
                user_prefs_path: default_user_prefs_path(),
                arch_write_enabled: flags.root.is_none(),
                default_base_ref: flags.base.clone(),
                port: flags.port.unwrap_or(0),
            },
            !flags.no_open,
        )
        .map_err(|e| e.to_string())?;
        return Ok(0);
    }

    let fmt_opts = FormatOptions {
        max_tokens: flags.max_tokens,
        json: flags.json,
        lang: flags.lang,
    };

    if matches!(cmd, CommandKind::Init) {
        let discovery = discover_init_inputs(&project_root, flags.project.as_deref())
            .map_err(|e| e.to_string())?;
        let spec = generate_initial_arch(&discovery, flags.lang == OutputLang::Sv);
        if flags.write {
            if arch_path.exists() && !flags.force {
                return Err(format!(
                    "{} finns redan. Använd --force för att skriva över.",
                    arch_path.display()
                ));
            }
            write_arch_atomic(&arch_path, &spec).map_err(|e| e.to_string())?;
        }
        let target_label = arch_path.display().to_string();
        println!("{}", format_init(&spec, &target_label, flags.write, &fmt_opts));
        return Ok(0);
    }

    if matches!(cmd, CommandKind::Setup) {
        let discovery = discover_init_inputs(&project_root, flags.project.as_deref())
            .map_err(|e| e.to_string())?;
        let existing = inspect_setup_state(&project_root, &arch_path).map_err(|e| e.to_string())?;
        let plan = plan_project_setup(&discovery, &existing, flags.lang == OutputLang::Sv, flags.force);
        if flags.write {
            apply_setup_plan(&project_root, &arch_path, &plan).map_err(|e| e.to_string())?;
        }
        println!("{}", format_setup(&plan, flags.write, &fmt_opts));
        return Ok(0);
    }

    if matches!(cmd, CommandKind::Diff) {
        let base_ref = match flags.base.clone() {
            Some(r) => r,
            None => resolve_default_base_ref(&project_root).map_err(|e| e.to_string())?,
        };
        let (resolved_ref, base_spec, base_snap) =
            load_git_baseline(&project_root, &arch_path, &base_ref).map_err(|e| e.to_string())?;
        let base_eval = evaluate_architecture_with_docs(
            &base_spec,
            &base_snap.files,
            &base_snap.docs,
            flags.strict,
        )
        .map_err(|e| e.to_string())?;
        let cur_spec =
            load_arch_spec_in_root(&project_root, &arch_path).map_err(|e| e.to_string())?;
        let cur_snap = load_or_scan_project(&project_root, &cur_spec, cache_path.as_deref())
            .map_err(|e| e.to_string())?;
        let cur_eval = evaluate_architecture_with_docs(
            &cur_spec,
            &cur_snap.files,
            &cur_snap.docs,
            flags.strict,
        )
        .map_err(|e| e.to_string())?;
        let diff = compute_arch_diff(&resolved_ref, &base_eval, &cur_eval);
        println!("{}", format_diff(&diff, &fmt_opts));
        let has_new_red = flags.strict
            && diff
                .findings_added
                .iter()
                .any(|f| f.severity == Severity::Red);
        return Ok(if has_new_red { 1 } else { 0 });
    }

    if matches!(cmd, CommandKind::Trend) {
        let spec = load_arch_spec_in_root(&project_root, &arch_path).map_err(|e| e.to_string())?;
        let points = collect_git_trend_points(&project_root, &arch_path, flags.limit.unwrap_or(6))
            .map_err(|e| e.to_string())?;
        let report = build_trend_report(&spec.meta.project, points);
        println!("{}", format_trend(&report, &fmt_opts));
        return Ok(0);
    }

    let spec = load_arch_spec_in_root(&project_root, &arch_path).map_err(|e| e.to_string())?;
    let snapshot =
        load_or_scan_project(&project_root, &spec, cache_path.as_deref())
            .map_err(|e| e.to_string())?;
    let analysis = evaluate_architecture_full(
        &spec,
        &snapshot.files,
        &snapshot.docs,
        &snapshot.unindexed_docs,
        flags.strict,
    )
    .map_err(|e| e.to_string())?;

    match cmd {
        CommandKind::Init | CommandKind::Setup | CommandKind::Ui | CommandKind::Diff | CommandKind::Trend => {
            unreachable!()
        }
        CommandKind::Check => {
            let cuts = compute_cycle_cuts(&analysis);
            println!("{}", format_check_with_cuts(&analysis.report, &cuts, &fmt_opts));
            Ok(if analysis.report.red_count == 0 { 0 } else { 1 })
        }
        CommandKind::Overview => {
            let report = compute_overview(&analysis, flags.zone.as_deref())
                .map_err(|e| e.to_string())?;
            println!("{}", format_overview(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Find(query) => {
            let report = find_matches(&analysis, &query, flags.zone.as_deref())
                .map_err(|e| e.to_string())?;
            println!("{}", format_find(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Focus(target) => {
            let mut report = compute_focus(&analysis, &target, flags.depth)
                .map_err(|e| e.to_string())?;
            attach_focus_tests(&mut report, &analysis, &snapshot.test_files);
            println!("{}", format_focus(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Brief(target) => {
            let mut report = compute_brief_report(&analysis, &snapshot.test_files, &target)
                .map_err(|e| e.to_string())?;
            let learnings = load_block_learnings(&project_root, &spec);
            attach_brief_learnings(&mut report, &learnings);
            let brief_opts = FormatOptions {
                max_tokens: if flags.max_tokens_explicit {
                    flags.max_tokens
                } else {
                    DEFAULT_BRIEF_MAX_TOKENS
                },
                ..fmt_opts
            };
            println!("{}", format_brief(&report, &brief_opts));
            Ok(0)
        }
        CommandKind::Export => {
            let fmt = flags.format.as_deref().unwrap_or("svg");
            if !fmt.eq_ignore_ascii_case("svg") {
                return Err(format!("Stödjer bara --format svg i CLI (fick '{fmt}')."));
            }
            let theme = flags.theme.as_deref().unwrap_or("dark");
            if !is_valid_theme_name(theme) {
                return Err(format!("Ogiltigt tema för --theme: '{theme}'."));
            }
            let layout_path = flags
                .layout
                .clone()
                .unwrap_or_else(|| project_root.join("docs").join("arch.layout.json"));
            let saved_layout = load_layout_spec(&layout_path).map_err(|e| e.to_string())?;
            let model = compute_ui_model(&analysis, saved_layout.as_ref());
            let svg = render_ui_model_svg(&model, theme, !flags.show_detours);
            if let Some(out_path) = &flags.out {
                if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(out_path, svg.as_bytes()).map_err(|e| e.to_string())?;
                println!("OK EXPORT SVG -> {}", out_path.display());
            } else {
                print!("{svg}");
            }
            Ok(0)
        }
        CommandKind::Api(target) => {
            let report = compute_api_report(&analysis, &target)
                .map_err(|e| e.to_string())?;
            println!("{}", format_api(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Refs(query) => {
            let report = compute_refs_report(&analysis, &query, flags.zone.as_deref())
                .map_err(|e| e.to_string())?;
            println!("{}", format_refs(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Cleanup(block_filter) => {
            let report = compute_cleanup_report(
                &analysis,
                flags.zone.as_deref(),
                block_filter.as_deref(),
            )
            .map_err(|e| e.to_string())?;
            println!("{}", format_cleanup(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Impact(target) => {
            let report = compute_impact(&analysis, &target, flags.depth)
                .map_err(|e| e.to_string())?;
            println!("{}", format_impact(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Path(from, to) => {
            let decision = check_path(&analysis, &from, &to)
                .map_err(|e| e.to_string())?;
            println!("{}", format_path(&decision, &fmt_opts));
            Ok(0)
        }
        CommandKind::Why(from, to) => {
            let report = compute_edge_detail(&analysis, &from, &to)
                .map_err(|e| e.to_string())?;
            println!("{}", format_edge_detail(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Heat => {
            let days = flags.days.unwrap_or(DEFAULT_HEAT_DAYS);
            let min_commits = flags.min_commits.unwrap_or(DEFAULT_MIN_SHARED_COMMITS);
            let (commits, commit_limit_reached) = collect_git_heat_commits(&project_root, days)
                .map_err(|e| e.to_string())?;
            let report = compute_heat_report(
                &analysis,
                &commits,
                days,
                min_commits,
                flags.zone.as_deref(),
                commit_limit_reached,
            )
            .map_err(|e| e.to_string())?;
            println!("{}", format_heat(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Flow(flow_id) => {
            let report = compute_flow_report(&analysis, flow_id.as_deref())
                .map_err(|e| e.to_string())?;
            println!("{}", format_flow(&report, &fmt_opts));
            Ok(0)
        }
        CommandKind::Matrix(filter) => {
            let report = compute_matrix_report(&analysis, filter.as_deref(), flags.gaps)
                .map_err(|e| e.to_string())?;
            println!("{}", format_matrix(&report, &fmt_opts));
            Ok(0)
        }
    }
}

fn ensure_arg_count(rest: &[String], expected: usize, usage: &str) -> Result<(), String> {
    if rest.len() != expected {
        return Err(format!(
            "Fel antal argument för `{usage}` (fick {}, förväntade {expected}).",
            rest.len()
        ));
    }
    Ok(())
}
