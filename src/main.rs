use nordarch::agent_format::{
    format_api, format_check, format_diff, format_find, format_flow, format_focus, format_impact,
    format_init, format_matrix, format_overview, format_path, format_refs, FormatOptions,
    OutputLang, DEFAULT_MAX_TOKENS,
};
use nordarch::analyzer::{
    check_path, compute_api_report, compute_arch_diff, compute_flow_report, compute_focus,
    compute_impact, compute_matrix_report, compute_overview, compute_refs_report,
    evaluate_architecture_with_docs, find_matches, generate_initial_arch,
};
use nordarch::local_server::{serve_ui, UiServerConfig};
use nordarch::schema::Severity;
use nordarch::storage::{
    discover_init_inputs, load_arch_spec_in_root, load_git_baseline, load_or_scan_project,
    resolve_default_base_ref, write_arch_atomic,
};
use std::env;
use std::path::{Path, PathBuf};
use std::process;

mod main_help;
mod main_write;

#[derive(Debug)]
struct CliFlags {
    root: Option<PathBuf>,
    arch: Option<PathBuf>,
    cache: Option<PathBuf>,
    no_cache: bool,
    strict: bool,
    json: bool,
    max_tokens: usize,
    zone: Option<String>,
    depth: Option<usize>,
    port: Option<u16>,
    no_open: bool,
    layout: Option<PathBuf>,
    lang: OutputLang,
    write: bool,
    force: bool,
    gaps: bool,
    project: Option<String>,
    base: Option<String>,
}

impl Default for CliFlags {
    fn default() -> Self {
        Self {
            root: None,
            arch: None,
            cache: None,
            no_cache: false,
            strict: false,
            json: false,
            max_tokens: DEFAULT_MAX_TOKENS,
            zone: None,
            depth: None,
            port: None,
            no_open: false,
            layout: None,
            lang: OutputLang::En,
            write: false,
            force: false,
            gaps: false,
            project: None,
            base: None,
        }
    }
}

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

    let is_write_cmd = matches!(args[0].as_str(), "block" | "drift" | "proposal")
        || (args[0] == "matrix" && args.get(1).map(String::as_str) == Some("set"));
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

fn parse_args(args: &[String]) -> Result<(String, Vec<String>, CliFlags), String> {
    let mut positional: Vec<String> = Vec::new();
    let mut flags = CliFlags::default();
    let mut i = 0usize;

    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--strict" => flags.strict = true,
            "--json" => flags.json = true,
            "--no-cache" => flags.no_cache = true,
            "--no-open" => flags.no_open = true,
            "--write" => flags.write = true,
            "--force" => flags.force = true,
            "--gaps" => flags.gaps = true,
            "--base" => {
                flags.base = Some(next_value(args, &mut i, "--base")?);
            }
            "--root" => {
                flags.root = Some(PathBuf::from(next_value(args, &mut i, "--root")?));
            }
            "--arch" => {
                flags.arch = Some(PathBuf::from(next_value(args, &mut i, "--arch")?));
            }
            "--cache" => {
                flags.cache = Some(PathBuf::from(next_value(args, &mut i, "--cache")?));
            }
            "--layout" => {
                flags.layout = Some(PathBuf::from(next_value(args, &mut i, "--layout")?));
            }
            "--lang" => {
                let raw = next_value(args, &mut i, "--lang")?;
                flags.lang = OutputLang::from_flag(&raw)?;
            }
            "--project" => {
                flags.project = Some(next_value(args, &mut i, "--project")?);
            }
            "--port" => {
                let raw = next_value(args, &mut i, "--port")?;
                let parsed: u16 = raw
                    .parse()
                    .map_err(|_| format!("Ogiltig port för --port: '{raw}'"))?;
                flags.port = Some(parsed);
            }
            "--zone" => {
                flags.zone = Some(next_value(args, &mut i, "--zone")?);
            }
            "--max-tokens" => {
                let raw = next_value(args, &mut i, "--max-tokens")?;
                let parsed: usize = raw
                    .parse()
                    .map_err(|_| format!("Ogiltigt heltal för --max-tokens: '{raw}'"))?;
                if parsed == 0 {
                    return Err("--max-tokens måste vara större än 0.".to_string());
                }
                flags.max_tokens = parsed;
            }
            "--depth" => {
                let raw = next_value(args, &mut i, "--depth")?;
                let parsed: usize = raw
                    .parse()
                    .map_err(|_| format!("Ogiltigt heltal för --depth: '{raw}'"))?;
                if parsed == 0 {
                    return Err("--depth måste vara större än 0.".to_string());
                }
                flags.depth = Some(parsed);
            }
            other if other.starts_with('-') => {
                return Err(format!("Okänd flagga: '{other}'. Kör `nordarch --help`."));
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    if positional.is_empty() {
        return Err("Saknar kommando. Kör `nordarch --help`.".to_string());
    }
    let cmd = positional.remove(0);
    Ok((cmd, positional, flags))
}

fn next_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("Flaggan {flag} kräver ett värde."))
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
    Check,
    Overview,
    Find(String),
    Focus(String),
    Api(String),
    Refs(String),
    Impact(String),
    Path(String, String),
    Flow(Option<String>),
    Matrix(Option<String>),
    Diff,
    Ui,
}

fn parse_command(cmd: &str, rest: &[String]) -> Result<CommandKind, String> {
    match cmd {
        "init" => {
            ensure_arg_count(rest, 0, "init")?;
            Ok(CommandKind::Init)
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
        "api" => {
            ensure_arg_count(rest, 1, "api <kloss|fil>")?;
            Ok(CommandKind::Api(rest[0].clone()))
        }
        "refs" => {
            ensure_arg_count(rest, 1, "refs <symbol>")?;
            Ok(CommandKind::Refs(rest[0].clone()))
        }
        "impact" => {
            ensure_arg_count(rest, 1, "impact <kloss|fil>")?;
            Ok(CommandKind::Impact(rest[0].clone()))
        }
        "path" => {
            ensure_arg_count(rest, 2, "path <A> <B>")?;
            Ok(CommandKind::Path(rest[0].clone(), rest[1].clone()))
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

    let spec = load_arch_spec_in_root(&project_root, &arch_path).map_err(|e| e.to_string())?;
    let snapshot =
        load_or_scan_project(&project_root, &spec, cache_path.as_deref())
            .map_err(|e| e.to_string())?;
    let analysis =
        evaluate_architecture_with_docs(&spec, &snapshot.files, &snapshot.docs, flags.strict)
            .map_err(|e| e.to_string())?;

    match cmd {
        CommandKind::Init | CommandKind::Ui | CommandKind::Diff => unreachable!(),
        CommandKind::Check => {
            println!("{}", format_check(&analysis.report, &fmt_opts));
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
            let report = compute_focus(&analysis, &target, flags.depth)
                .map_err(|e| e.to_string())?;
            println!("{}", format_focus(&report, &fmt_opts));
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
