use nordarch::agent_format::{OutputLang, DEFAULT_MAX_TOKENS};
use nordarch::storage::MAX_HEAT_DAYS;
use std::path::PathBuf;

#[derive(Debug)]
pub(crate) struct CliFlags {
    pub(crate) root: Option<PathBuf>,
    pub(crate) arch: Option<PathBuf>,
    pub(crate) cache: Option<PathBuf>,
    pub(crate) no_cache: bool,
    pub(crate) strict: bool,
    pub(crate) json: bool,
    pub(crate) max_tokens: usize,
    pub(crate) max_tokens_explicit: bool,
    pub(crate) zone: Option<String>,
    pub(crate) depth: Option<usize>,
    pub(crate) port: Option<u16>,
    pub(crate) no_open: bool,
    pub(crate) layout: Option<PathBuf>,
    pub(crate) lang: OutputLang,
    pub(crate) write: bool,
    pub(crate) force: bool,
    pub(crate) gaps: bool,
    pub(crate) project: Option<String>,
    pub(crate) base: Option<String>,
    pub(crate) file: Option<String>,
    pub(crate) stdin: bool,
    pub(crate) hook_stdin: bool,
    pub(crate) hook_format: Option<String>,
    pub(crate) changed: bool,
    pub(crate) hooks: bool,
    pub(crate) threshold_pct: Option<u8>,
    pub(crate) limit: Option<usize>,
    pub(crate) days: Option<u32>,
    pub(crate) min_commits: Option<usize>,
    pub(crate) format: Option<String>,
    pub(crate) out: Option<PathBuf>,
    pub(crate) theme: Option<String>,
    pub(crate) show_detours: bool,
    pub(crate) kind: Option<String>,
    pub(crate) pure_only: bool,
    pub(crate) title: Option<String>,
    pub(crate) blocks: Option<String>,
    pub(crate) paths: Option<String>,
    pub(crate) groups: Option<usize>,
    pub(crate) forbid_new_edges_out: bool,
    pub(crate) allow_breaking: bool,
    pub(crate) allow_new_red: bool,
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
            max_tokens_explicit: false,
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
            file: None,
            stdin: false,
            hook_stdin: false,
            hook_format: None,
            changed: false,
            hooks: false,
            threshold_pct: None,
            limit: None,
            days: None,
            min_commits: None,
            format: None,
            out: None,
            theme: None,
            show_detours: false,
            kind: None,
            pure_only: false,
            title: None,
            blocks: None,
            paths: None,
            groups: None,
            forbid_new_edges_out: false,
            allow_breaking: false,
            allow_new_red: false,
        }
    }
}

pub(crate) fn parse_args(args: &[String]) -> Result<(String, Vec<String>, CliFlags), String> {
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
            "--show-detours" => flags.show_detours = true,
            "--pure" => flags.pure_only = true,
            "--forbid-new-edges-out" => flags.forbid_new_edges_out = true,
            "--allow-breaking" => flags.allow_breaking = true,
            "--allow-new-red" => flags.allow_new_red = true,
            "--stdin" => flags.stdin = true,
            "--hook-stdin" => flags.hook_stdin = true,
            "--hook-format" => {
                flags.hook_format = Some(next_value(args, &mut i, "--hook-format")?);
            }
            "--changed" => flags.changed = true,
            "--hooks" => flags.hooks = true,
            "--title" => {
                flags.title = Some(next_value(args, &mut i, "--title")?);
            }
            "--blocks" => {
                flags.blocks = Some(next_value(args, &mut i, "--blocks")?);
            }
            "--paths" => {
                flags.paths = Some(next_value(args, &mut i, "--paths")?);
            }
            "--groups" => {
                let raw = next_value(args, &mut i, "--groups")?;
                let parsed: usize = raw
                    .parse()
                    .map_err(|_| format!("Ogiltigt heltal för --groups: '{raw}'"))?;
                if !(2..=4).contains(&parsed) {
                    return Err("--groups måste vara mellan 2 och 4.".to_string());
                }
                flags.groups = Some(parsed);
            }
            "--kind" => {
                flags.kind = Some(next_value(args, &mut i, "--kind")?);
            }
            "--limit" => {
                let raw = next_value(args, &mut i, "--limit")?;
                let parsed: usize = raw
                    .parse()
                    .map_err(|_| format!("Ogiltigt heltal för --limit: '{raw}'"))?;
                if parsed == 0 {
                    return Err("--limit måste vara större än 0.".to_string());
                }
                flags.limit = Some(parsed);
            }
            "--days" => {
                let raw = next_value(args, &mut i, "--days")?;
                let parsed: u32 = raw
                    .parse()
                    .map_err(|_| format!("Ogiltigt heltal för --days: '{raw}'"))?;
                if parsed == 0 || parsed > MAX_HEAT_DAYS {
                    return Err(format!("--days måste vara mellan 1 och {MAX_HEAT_DAYS}."));
                }
                flags.days = Some(parsed);
            }
            "--min-commits" => {
                let raw = next_value(args, &mut i, "--min-commits")?;
                let parsed: usize = raw
                    .parse()
                    .map_err(|_| format!("Ogiltigt heltal för --min-commits: '{raw}'"))?;
                if parsed == 0 || parsed > 100 {
                    return Err("--min-commits måste vara mellan 1 och 100.".to_string());
                }
                flags.min_commits = Some(parsed);
            }
            "--format" => {
                flags.format = Some(next_value(args, &mut i, "--format")?);
            }
            "--out" => {
                flags.out = Some(PathBuf::from(next_value(args, &mut i, "--out")?));
            }
            "--theme" => {
                flags.theme = Some(next_value(args, &mut i, "--theme")?);
            }
            "--base" => {
                flags.base = Some(next_value(args, &mut i, "--base")?);
            }
            "--file" => {
                flags.file = Some(next_value(args, &mut i, "--file")?);
            }
            "--threshold" => {
                let raw = next_value(args, &mut i, "--threshold")?;
                let parsed: f64 = raw
                    .parse()
                    .map_err(|_| format!("Ogiltigt tal för --threshold: '{raw}' (ange 0.01–1.0)."))?;
                if !parsed.is_finite() || parsed < 0.01 || parsed > 1.0 {
                    return Err("--threshold måste vara mellan 0.01 och 1.0.".to_string());
                }
                let pct = (parsed * 100.0).round().clamp(1.0, 100.0) as u8;
                flags.threshold_pct = Some(pct);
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
                flags.max_tokens_explicit = true;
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
