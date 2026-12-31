use crate::main_args::CliFlags;
use nordarch::agent_format::{format_guard, FormatOptions, OutputLang};
use nordarch::analyzer::{
    evaluate_guard_batch_deltas, evaluate_guard_file_delta, format_antigravity_hook_response,
    parse_hook_stdin_json, reconstruct_edited_source, CanonicalCompiledRules, HookProtocol,
};
use nordarch::schema::{normalize_rel_path, Lang};
use nordarch::storage::{
    canonical_clean_path, collect_git_changed_files, is_git_repo, load_arch_spec_in_root,
    load_git_file_text,
};
use std::io::Read;
use std::path::{Path, PathBuf};

pub(crate) fn run_guard(
    project_root: &Path,
    arch_path: &Path,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let mode_count = usize::from(flags.hook_stdin)
        + usize::from(flags.file.is_some())
        + usize::from(flags.changed);
    if mode_count != 1 {
        return Err(
            "Ange exakt ett läge för `nordarch guard`: `--hook-stdin`, `--file <sökväg>` eller `--changed`."
                .to_string(),
        );
    }

    let spec = load_arch_spec_in_root(project_root, arch_path).map_err(|e| e.to_string())?;
    let compiled = CanonicalCompiledRules::new(&spec).map_err(|e| e.to_string())?;

    if flags.hook_stdin {
        return run_hook_stdin_mode(project_root, &spec.meta.project, &compiled, flags, fmt_opts);
    }
    if let Some(raw_file) = flags.file.as_deref() {
        return run_single_file_mode(
            project_root,
            &spec.meta.project,
            &compiled,
            raw_file,
            flags,
            fmt_opts,
        );
    }
    run_changed_mode(project_root, &spec.meta.project, &compiled, flags, fmt_opts)
}

fn parse_hook_protocol(raw: Option<&str>) -> Result<HookProtocol, String> {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        None | Some("auto") => Ok(HookProtocol::Auto),
        Some("antigravity") => Ok(HookProtocol::Antigravity),
        Some("claude") => Ok(HookProtocol::Claude),
        Some(other) => Err(format!(
            "Ogiltigt värde för --hook-format: '{other}' (använd auto, antigravity eller claude)."
        )),
    }
}

fn run_hook_stdin_mode(
    project_root: &Path,
    project_name: &str,
    compiled: &CanonicalCompiledRules,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let requested = parse_hook_protocol(flags.hook_format.as_deref())?;
    let mut raw_stdin = String::new();
    std::io::stdin()
        .read_to_string(&mut raw_stdin)
        .map_err(|e| format!("Kunde inte läsa stdin: {e}"))?;

    let parsed = match parse_hook_stdin_json(&raw_stdin, requested) {
        Ok(req) => req,
        Err(err) => {
            if requested == HookProtocol::Claude {
                eprintln!("Fel: {err}");
                return Ok(2);
            }
            println!(
                "{}",
                serde_json::json!({ "decision": "deny", "reason": format!("NordArch guard: {err}") })
            );
            return Ok(0);
        }
    };

    let Some(req) = parsed else {
        if requested != HookProtocol::Claude {
            println!(r#"{{"decision":"allow"}}"#);
        }
        return Ok(0);
    };

    let lang = if fmt_opts.lang == OutputLang::Sv {
        Lang::Sv
    } else {
        Lang::En
    };

    if compiled.is_empty() {
        if req.protocol == HookProtocol::Antigravity {
            println!(r#"{{"decision":"allow"}}"#);
        }
        return Ok(0);
    }

    let Some((rel_path, full_path)) = resolve_path_within_root(project_root, &req.raw_path) else {
        if req.protocol == HookProtocol::Antigravity {
            println!(r#"{{"decision":"allow"}}"#);
        }
        return Ok(0);
    };

    let existing = if full_path.is_file() {
        match std::fs::read_to_string(&full_path) {
            Ok(txt) => txt,
            Err(err) => {
                if req.protocol == HookProtocol::Antigravity {
                    println!(
                        "{}",
                        serde_json::json!({
                            "decision": "deny",
                            "reason": format!("NordArch guard: kunde inte läsa '{rel_path}': {err}")
                        })
                    );
                    return Ok(0);
                }
                return Err(format!("Kunde inte läsa '{rel_path}': {err}"));
            }
        }
    } else {
        String::new()
    };
    let existing_norm = existing.replace("\r\n", "\n").replace('\r', "\n");
    let next_source = reconstruct_edited_source(&existing_norm, &req.ops);
    let report = evaluate_guard_file_delta(
        project_name,
        compiled,
        &rel_path,
        &existing_norm,
        &next_source,
        flags.strict,
    );

    if req.protocol == HookProtocol::Antigravity {
        println!("{}", format_antigravity_hook_response(&report, lang));
        return Ok(0);
    }

    if fmt_opts.json {
        println!("{}", format_guard(&report, fmt_opts));
    } else if report.blocked || !report.violations.is_empty() {
        eprintln!("{}", format_guard(&report, fmt_opts));
    }
    Ok(if report.blocked { 2 } else { 0 })
}

fn run_single_file_mode(
    project_root: &Path,
    project_name: &str,
    compiled: &CanonicalCompiledRules,
    raw_file: &str,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    let Some((rel_path, full_path)) = resolve_path_within_root(project_root, raw_file) else {
        return Err(format!(
            "Sökvägen '{raw_file}' ligger utanför projektroten '{}'.",
            project_root.display()
        ));
    };

    let (old_source, new_source) = if flags.stdin {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("Kunde inte läsa stdin: {e}"))?;
        let existing = if full_path.is_file() {
            std::fs::read_to_string(&full_path)
                .map_err(|e| format!("Kunde inte läsa '{}': {e}", full_path.display()))?
        } else {
            String::new()
        };
        (existing, buf)
    } else {
        if !full_path.is_file() {
            return Err(format!("Filen finns inte: '{}'.", full_path.display()));
        }
        let cur = std::fs::read_to_string(&full_path)
            .map_err(|e| format!("Kunde inte läsa '{}': {e}", full_path.display()))?;
        let base_ref = flags.base.as_deref().unwrap_or("HEAD");
        let old = if is_git_repo(project_root) {
            load_git_file_text(project_root, base_ref, &rel_path)
                .map_err(|e| e.to_string())?
                .unwrap_or_default()
        } else {
            String::new()
        };
        (old, cur)
    };

    let report = evaluate_guard_file_delta(
        project_name,
        compiled,
        &rel_path,
        &old_source,
        &new_source,
        flags.strict,
    );
    println!("{}", format_guard(&report, fmt_opts));
    Ok(if report.blocked { 2 } else { 0 })
}

fn run_changed_mode(
    project_root: &Path,
    project_name: &str,
    compiled: &CanonicalCompiledRules,
    flags: &CliFlags,
    fmt_opts: &FormatOptions,
) -> Result<i32, String> {
    if !is_git_repo(project_root) {
        return Err("Mappen ligger inte i ett Git-repo (krävs för `guard --changed`).".to_string());
    }
    let changed =
        collect_git_changed_files(project_root, flags.base.as_deref()).map_err(|e| e.to_string())?;
    let base_ref = flags.base.as_deref().unwrap_or("HEAD");
    let mut batch: Vec<(String, String, String)> = Vec::new();
    for rel in changed {
        let Some((norm_rel, full_path)) = resolve_path_within_root(project_root, &rel) else {
            continue;
        };
        if !full_path.is_file() {
            continue;
        }
        let Ok(cur) = std::fs::read_to_string(&full_path) else {
            continue;
        };
        let old = load_git_file_text(project_root, base_ref, &norm_rel)
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        batch.push((norm_rel, old, cur));
    }

    let report = evaluate_guard_batch_deltas(project_name, compiled, &batch, flags.strict);
    println!("{}", format_guard(&report, fmt_opts));
    Ok(if report.blocked { 2 } else { 0 })
}

fn resolve_path_within_root(project_root: &Path, raw_path: &str) -> Option<(String, PathBuf)> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let canon_root = canonical_clean_path(project_root);
    let candidate = Path::new(trimmed);
    let abs = if candidate.is_absolute() {
        normalize_lexical_path(candidate)
    } else {
        normalize_lexical_path(&canon_root.join(candidate))
    };
    let abs_cmp = canonicalize_with_existing_ancestor(&abs);

    let root_str = normalize_abs_key(&canon_root);
    let target_str = normalize_abs_key(&abs_cmp);
    let prefix = format!("{root_str}/");
    let rel = if cfg!(windows) {
        if target_str.len() <= prefix.len()
            || !target_str[..prefix.len()].eq_ignore_ascii_case(&prefix)
        {
            return None;
        }
        &target_str[prefix.len()..]
    } else {
        target_str.strip_prefix(&prefix)?
    };
    Some((normalize_rel_path(rel), abs_cmp))
}

fn canonicalize_with_existing_ancestor(abs: &Path) -> PathBuf {
    let mut cur = abs;
    let mut missing_tail: Vec<&std::ffi::OsStr> = Vec::new();
    while !cur.exists() {
        if let Some(name) = cur.file_name() {
            missing_tail.push(name);
        }
        match cur.parent() {
            Some(p) if p != cur => cur = p,
            _ => return abs.to_path_buf(),
        }
    }
    let mut resolved = canonical_clean_path(cur);
    for seg in missing_tail.into_iter().rev() {
        resolved.push(seg);
    }
    resolved
}

fn normalize_lexical_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn normalize_abs_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let stripped = raw.strip_prefix("//?/").unwrap_or(&raw);
    stripped.trim_end_matches('/').to_string()
}
