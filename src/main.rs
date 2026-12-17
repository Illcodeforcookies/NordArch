use nordarch::agent_format::{
    format_check, format_find, format_focus, format_impact, format_overview, format_path,
    FormatOptions, DEFAULT_MAX_TOKENS,
};
use nordarch::analyzer::{
    check_path, compute_focus, compute_impact, compute_overview, evaluate_architecture,
    find_matches,
};
use nordarch::local_server::{serve_ui, UiServerConfig};
use nordarch::storage::{load_arch_spec, load_or_scan_project};
use std::env;
use std::path::{Path, PathBuf};
use std::process;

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
        }
    }
}

fn print_help() {
    println!(
        concat!(
            "nordarch {} — Lokalt, deterministiskt arkitekturverktyg\n",
            "\n",
            "Kommandon:\n",
            "  nordarch check [--strict]          Kontrollera regler, cirklar och drift (exit 0/1)\n",
            "  nordarch overview [--zone <id>]    Kompakt zoner- och byggklossöversikt\n",
            "  nordarch find <ord> [--zone <id>]  Sök klossar, filer och symboler\n",
            "  nordarch focus <kloss|fil>         Detaljkort för kloss/fil (--depth N)\n",
            "  nordarch impact <kloss|fil>        Sprängradie nedströms (--depth N)\n",
            "  nordarch path <A> <B>              Pröva om A får importera B (ALLOW/DENY)\n",
            "  nordarch ui [--port N] [--no-open] Starta lokal webbserver och Fast Stadsplan-UI\n",
            "\n",
            "Flaggor:\n",
            "  --root <mapp>       Projektrot (standard: . ; extern --root är skrivskyddad utan --cache)\n",
            "  --arch <fil>        Sökväg till arch.json (standard: <root>/docs/arch.json)\n",
            "  --cache <fil>       Sökväg till inkrementell observed.json-cache\n",
            "  --layout <fil>      Sökväg till arch.layout.json (annars skrivskyddad med --root)\n",
            "  --port <port>       Lokal port för `ui` (standard: 0 = automatisk ledig port)\n",
            "  --no-open           Starta `ui`-server utan att öppna Edge\n",
            "  --no-cache          Inaktivera cacheläsning och cacheskrivning\n",
            "  --max-tokens <N>    Hårt tokentak för radtext (standard: {})\n",
            "  --json              Skriv maskinläsbar JSON-utdata\n",
            "  --version | -V      Visa version\n",
            "  --help    | -h      Visa hjälptext"
        ),
        env!("CARGO_PKG_VERSION"),
        DEFAULT_MAX_TOKENS
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        return;
    }
    if args.len() == 1 && (args[0] == "--version" || args[0] == "-V") {
        println!("nordarch {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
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
    Check,
    Overview,
    Find(String),
    Focus(String),
    Impact(String),
    Path(String, String),
    Ui,
}

fn parse_command(cmd: &str, rest: &[String]) -> Result<CommandKind, String> {
    match cmd {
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
        "impact" => {
            ensure_arg_count(rest, 1, "impact <kloss|fil>")?;
            Ok(CommandKind::Impact(rest[0].clone()))
        }
        "path" => {
            ensure_arg_count(rest, 2, "path <A> <B>")?;
            Ok(CommandKind::Path(rest[0].clone(), rest[1].clone()))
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
        serve_ui(
            UiServerConfig {
                project_root,
                arch_path,
                cache_path,
                layout_read_path,
                layout_write_path,
                port: flags.port.unwrap_or(0),
            },
            !flags.no_open,
        )
        .map_err(|e| e.to_string())?;
        return Ok(0);
    }

    let spec = load_arch_spec(&arch_path).map_err(|e| e.to_string())?;
    let snapshot =
        load_or_scan_project(&project_root, &spec, cache_path.as_deref())
            .map_err(|e| e.to_string())?;
    let analysis =
        evaluate_architecture(&spec, &snapshot.files, flags.strict)
            .map_err(|e| e.to_string())?;

    let fmt_opts = FormatOptions {
        max_tokens: flags.max_tokens,
        json: flags.json,
    };

    match cmd {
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
        CommandKind::Ui => unreachable!(),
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
