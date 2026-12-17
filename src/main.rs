use nordarch::agent_format::{
    format_check, format_find, format_focus, format_impact, format_init, format_overview,
    format_path, FormatOptions, OutputLang, DEFAULT_MAX_TOKENS,
};
use nordarch::analyzer::{
    check_path, compute_focus, compute_impact, compute_overview, evaluate_architecture_with_docs,
    find_matches, generate_initial_arch,
};
use nordarch::local_server::{serve_ui, UiServerConfig};
use nordarch::storage::{
    discover_init_inputs, load_arch_spec_in_root, load_or_scan_project, write_arch_atomic,
};
use std::env;
use std::path::{Path, PathBuf};
use std::process;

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
    project: Option<String>,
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
            project: None,
        }
    }
}

fn print_help(lang: OutputLang) {
    if lang == OutputLang::En {
        println!(
            concat!(
                "nordarch {} — Local, deterministic architecture tool\n",
                "\n",
                "Commands:\n",
                "  nordarch init [--write] [--force]   Generate initial arch.json from project (dry-run by default)\n",
                "  nordarch check [--strict]           Verify rules, cycles, drift and docs (exit 0/1)\n",
                "  nordarch overview [--zone <id>]     Compact zones and blocks overview\n",
                "  nordarch find <query> [--zone <id>] Search blocks, files, symbols and docs\n",
                "  nordarch focus <block|file>         Block/file details (--depth N)\n",
                "  nordarch impact <block|file>        Downstream blast radius (--depth N)\n",
                "  nordarch path <A> <B>               Test if A may import B (ALLOW/DENY)\n",
                "  nordarch block add|update ...       Add or update block atomically in arch.json\n",
                "  nordarch drift approve|reject ...   Map/reject unmapped files or proposals\n",
                "  nordarch matrix set ...             Set or append edge-case matrix cell\n",
                "  nordarch proposal add ...           Save AI proposal under .nordarch/proposals/\n",
                "  nordarch ui [--port N] [--no-open]  Start local web server and City Plan UI\n",
                "\n",
                "Flags:\n",
                "  --root <dir>        Project root (default: . ; external --root is read-only without --cache)\n",
                "  --arch <file>       Path to arch.json (default: <root>/docs/arch.json)\n",
                "  --cache <file>      Path to incremental observed.json cache\n",
                "  --layout <file>     Path to arch.layout.json (read-only with --root otherwise)\n",
                "  --lang <sv|en>      Output language for CLI text (default: en)\n",
                "  --write             Write docs/arch.json in `init` (requires --force to overwrite)\n",
                "  --force             Allow overwriting existing arch.json in `init --write`\n",
                "  --project <name>    Override project name in `init`\n",
                "  --port <port>       Local port for `ui` (default: 0 = auto free port)\n",
                "  --no-open           Start `ui` server without launching Edge\n",
                "  --no-cache          Disable cache read and write\n",
                "  --max-tokens <N>    Hard token budget for line output (default: {})\n",
                "  --json              Emit machine-readable JSON output\n",
                "  --version | -V      Show version\n",
                "  --help    | -h      Show help text"
            ),
            env!("CARGO_PKG_VERSION"),
            DEFAULT_MAX_TOKENS
        );
        return;
    }
    println!(
        concat!(
            "nordarch {} — Lokalt, deterministiskt arkitekturverktyg\n",
            "\n",
            "Kommandon:\n",
            "  nordarch init [--write] [--force]  Generera start-arch.json från projekt (dry-run som standard)\n",
            "  nordarch check [--strict]          Kontrollera regler, cirklar, drift och dokument (exit 0/1)\n",
            "  nordarch overview [--zone <id>]    Kompakt zoner- och byggklossöversikt\n",
            "  nordarch find <ord> [--zone <id>]  Sök klossar, filer, symboler och dokument\n",
            "  nordarch focus <kloss|fil>         Detaljkort för kloss/fil (--depth N)\n",
            "  nordarch impact <kloss|fil>        Sprängradie nedströms (--depth N)\n",
            "  nordarch path <A> <B>              Pröva om A får importera B (ALLOW/DENY)\n",
            "  nordarch block add|update ...      Skapa eller uppdatera kloss atomiskt i arch.json\n",
            "  nordarch drift approve|reject ...  Godkänn/avslå driftfil eller förslag\n",
            "  nordarch matrix set ...            Sätt eller lägg till kantfallscell i matris\n",
            "  nordarch proposal add ...          Spara AI-förslag under .nordarch/proposals/\n",
            "  nordarch ui [--port N] [--no-open] Starta lokal webbserver och Fast Stadsplan-UI\n",
            "\n",
            "Flaggor:\n",
            "  --root <mapp>       Projektrot (standard: . ; extern --root är skrivskyddad utan --cache)\n",
            "  --arch <fil>        Sökväg till arch.json (standard: <root>/docs/arch.json)\n",
            "  --cache <fil>       Sökväg till inkrementell observed.json-cache\n",
            "  --layout <fil>      Sökväg till arch.layout.json (annars skrivskyddad med --root)\n",
            "  --lang <sv|en>      Utdata-språk för CLI-radtext (standard: en)\n",
            "  --write             Skriv arch.json vid `init` (kräver --force för att skriva över)\n",
            "  --force             Tillåt överskrivning av befintlig arch.json vid `init --write`\n",
            "  --project <namn>    Eget projektnamn vid `init`\n",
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
        print_help(OutputLang::Sv);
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
        print_help(help_lang);
        return;
    }

    if matches!(args[0].as_str(), "block" | "drift" | "matrix" | "proposal") {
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
    Impact(String),
    Path(String, String),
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

    let spec = load_arch_spec_in_root(&project_root, &arch_path).map_err(|e| e.to_string())?;
    let snapshot =
        load_or_scan_project(&project_root, &spec, cache_path.as_deref())
            .map_err(|e| e.to_string())?;
    let analysis =
        evaluate_architecture_with_docs(&spec, &snapshot.files, &snapshot.docs, flags.strict)
            .map_err(|e| e.to_string())?;

    match cmd {
        CommandKind::Init | CommandKind::Ui => unreachable!(),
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
