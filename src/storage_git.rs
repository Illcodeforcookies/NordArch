use super::storage_includes::canonicalize_or_abs;
use super::storage_scan::{
    apply_cs_projects_to_files, detect_enabled_language, is_pure_test_path,
    scan_bytes_to_observed, EnabledLangs, IGNORED_DIRS,
};
use super::storage_write::StorageError;
use crate::analyzer::{BlockMatcher, CanonicalCompiledRules, ExcludeMatcher};
use crate::scanner_cs::parse_csproj_usings;
use crate::schema::{
    canonical_rules_hash, is_safe_rel_path, merge_arch_includes, normalize_rel_path,
    ArchIncludeSpec, ArchSpec, CanonicalBlockSpec, ObservedCsProject, ObservedSnapshot,
    OBSERVED_SCANNER_VERSION,
};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MAX_INCLUDE_DEPTH: usize = 16;

pub fn validate_git_ref(raw: &str) -> Result<String, StorageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(StorageError::new("Ogiltig Git-ref: måste vara 1–128 tecken."));
    }
    if trimmed.starts_with('-')
        || trimmed.ends_with('/')
        || trimmed.contains("..")
        || trimmed.contains("@{")
        || trimmed.contains("//")
        || trimmed.contains('\\')
    {
        return Err(StorageError::new(format!("Ogiltig Git-ref: '{trimmed}'")));
    }
    let valid_chars = trimmed.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-' | '~' | '^' | '@')
    });
    if !valid_chars {
        return Err(StorageError::new(format!("Ogiltig Git-ref: '{trimmed}'")));
    }
    Ok(trimmed.to_string())
}

pub fn is_git_repo(project_root: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(project_root)
        .args(["rev-parse", "--show-toplevel"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn resolve_default_base_ref(project_root: &Path) -> Result<String, StorageError> {
    for candidate in ["main", "master", "HEAD~1", "HEAD"] {
        if verify_commit_exists(project_root, candidate) {
            return Ok(candidate.to_string());
        }
    }
    Err(StorageError::new(
        "Hittade ingen giltig Git-basref (provade main, master, HEAD~1, HEAD).",
    ))
}

pub(super) fn resolve_commit_sha(
    project_root: &Path,
    git_ref: &str,
) -> Result<String, StorageError> {
    let rev = format!("{git_ref}^{{commit}}");
    let raw = run_git_bytes(project_root, &["rev-parse", "--verify", "--quiet", &rev])
        .map_err(|_| StorageError::new(format!("Okänd Git-commit/branch: '{git_ref}'.")))?;
    let sha = String::from_utf8_lossy(&raw).trim().to_ascii_lowercase();
    if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(StorageError::new(format!(
            "Oväntat SHA-svar för Git-ref '{git_ref}': '{sha}'."
        )));
    }
    Ok(sha)
}

pub(super) fn verify_commit_exists(project_root: &Path, git_ref: &str) -> bool {
    resolve_commit_sha(project_root, git_ref).is_ok()
}

pub(super) fn run_git_bytes(project_root: &Path, args: &[&str]) -> Result<Vec<u8>, StorageError> {
    let out = Command::new("git")
        .args(["-c", "core.quotepath=false"])
        .arg("-C")
        .arg(project_root)
        .args(args)
        .output()
        .map_err(|e| StorageError::new(format!("Kunde inte köra git: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(StorageError::new(if stderr.is_empty() {
            format!("git {:?} misslyckades.", args)
        } else {
            stderr
        }));
    }
    Ok(out.stdout)
}

fn normalize_abs_cmp(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let stripped = s.strip_prefix("//?/").unwrap_or(&s);
    stripped.trim_end_matches('/').to_string()
}

pub(super) fn resolve_repo_prefix(project_root: &Path) -> Result<(PathBuf, String), StorageError> {
    let raw = run_git_bytes(project_root, &["rev-parse", "--show-toplevel"])
        .map_err(|_| StorageError::new("Mappen ligger inte i ett Git-repo."))?;
    let out_str = String::from_utf8_lossy(&raw);
    let top_str = out_str
        .lines()
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| StorageError::new("Kunde inte läsa Git-repots toplevel."))?;
    let canon_top = canonicalize_or_abs(Path::new(top_str))
        .unwrap_or_else(|_| PathBuf::from(top_str));
    let canon_root = canonicalize_or_abs(project_root)
        .map_err(|e| StorageError::new(format!("Kunde inte lösa projektrot: {e}")))?;

    let top_s = normalize_abs_cmp(&canon_top);
    let root_s = normalize_abs_cmp(&canon_root);
    let repo_prefix = strip_prefix_ci(&root_s, &top_s).ok_or_else(|| {
        StorageError::new("Projektroten ligger utanför Git-repots toplevel.")
    })?;
    Ok((canon_root, repo_prefix))
}

pub(super) fn resolve_repo_prefix_and_verify(
    project_root: &Path,
    git_ref: &str,
) -> Result<(PathBuf, String), StorageError> {
    if !verify_commit_exists(project_root, git_ref) {
        return Err(StorageError::new(format!("Okänd Git-commit/branch: '{git_ref}'.")));
    }
    resolve_repo_prefix(project_root)
}

pub(super) fn resolve_repo_paths_and_verify(
    project_root: &Path,
    arch_path: &Path,
    git_ref: &str,
) -> Result<(String, String), StorageError> {
    let (canon_root, repo_prefix) = resolve_repo_prefix_and_verify(project_root, git_ref)?;
    let canon_arch = canonicalize_or_abs(arch_path).unwrap_or_else(|_| {
        if arch_path.is_absolute() {
            arch_path.to_path_buf()
        } else {
            canon_root.join(arch_path)
        }
    });
    let root_s = normalize_abs_cmp(&canon_root);
    let arch_s = normalize_abs_cmp(&canon_arch);
    let arch_rel = strip_prefix_ci(&arch_s, &root_s).unwrap_or_else(|| {
        normalize_rel_path(&arch_path.to_string_lossy())
    });
    let arch_git = join_git_path(&repo_prefix, &arch_rel);
    Ok((repo_prefix, arch_git))
}

pub(super) fn strip_prefix_ci(full: &str, prefix: &str) -> Option<String> {
    if full.eq_ignore_ascii_case(prefix) {
        return Some(String::new());
    }
    let with_slash = format!("{prefix}/");
    if full
        .get(..with_slash.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(&with_slash))
    {
        return full.get(with_slash.len()..).map(str::to_string);
    }
    None
}

fn join_git_path(prefix: &str, rel: &str) -> String {
    let clean_rel = normalize_rel_path(rel);
    if prefix.is_empty() {
        clean_rel
    } else if clean_rel == "." {
        prefix.to_string()
    } else {
        format!("{prefix}/{clean_rel}")
    }
}

fn git_show_text(project_root: &Path, git_ref: &str, git_path: &str) -> Result<String, StorageError> {
    let spec = format!("{git_ref}:{git_path}");
    let bytes = run_git_bytes(project_root, &["show", &spec])
        .map_err(|e| StorageError::new(format!("Saknar '{git_path}' i '{git_ref}': {e}")))?;
    String::from_utf8(bytes)
        .map_err(|_| StorageError::new(format!("Ogiltig UTF-8 i '{spec}'.")))
}

pub(super) fn load_git_arch_spec(
    project_root: &Path,
    git_ref: &str,
    repo_prefix: &str,
    arch_git_path: &str,
) -> Result<ArchSpec, StorageError> {
    let raw = git_show_text(project_root, git_ref, arch_git_path)?;
    let root_spec =
        ArchSpec::from_json_str_raw(&raw).map_err(|e| StorageError::new(e.to_string()))?;
    if root_spec.includes.is_empty() {
        root_spec
            .validate()
            .map_err(|e| StorageError::new(e.to_string()))?;
        return Ok(root_spec);
    }

    let arch_dir = arch_git_path
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default();
    let mut stack = vec![arch_git_path.to_string()];
    let mut visited = BTreeSet::new();
    let mut frags = Vec::new();

    for inc in &root_spec.includes {
        load_git_fragment(
            project_root,
            git_ref,
            repo_prefix,
            &arch_dir,
            inc,
            &mut stack,
            &mut visited,
            &mut frags,
            1,
        )?;
    }
    merge_arch_includes(root_spec, &frags).map_err(|e| StorageError::new(e.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn load_git_fragment(
    project_root: &Path,
    git_ref: &str,
    repo_prefix: &str,
    arch_dir: &str,
    raw_inc: &str,
    stack: &mut Vec<String>,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<ArchIncludeSpec>,
    depth: usize,
) -> Result<(), StorageError> {
    if depth > MAX_INCLUDE_DEPTH {
        return Err(StorageError::new(format!(
            "Include-djup överstiger maxgränsen ({MAX_INCLUDE_DEPTH}) vid '{raw_inc}'."
        )));
    }
    if !is_safe_rel_path(raw_inc) {
        return Err(StorageError::new(format!(
            "Ogiltig include-sökväg '{raw_inc}' i '{git_ref}'."
        )));
    }
    let norm = normalize_rel_path(raw_inc);
    let cand_root = join_git_path(repo_prefix, &norm);
    let (resolved, raw) = match git_show_text(project_root, git_ref, &cand_root) {
        Ok(txt) => (cand_root, txt),
        Err(_) if !arch_dir.is_empty() && arch_dir != repo_prefix => {
            let cand_dir = join_git_path(arch_dir, &norm);
            let txt = git_show_text(project_root, git_ref, &cand_dir)?;
            (cand_dir, txt)
        }
        Err(err) => return Err(err),
    };

    if stack.contains(&resolved) {
        return Err(StorageError::new(format!(
            "Cirkulär include i '{git_ref}': {}",
            stack.join(" -> ")
        )));
    }
    if !visited.insert(resolved.clone()) {
        return Ok(());
    }
    let frag = ArchIncludeSpec::from_json_str(&raw)
        .map_err(|e| StorageError::new(format!("{norm}: {e}")))?;

    stack.push(resolved);
    for sub in &frag.includes {
        load_git_fragment(
            project_root,
            git_ref,
            repo_prefix,
            arch_dir,
            sub,
            stack,
            visited,
            out,
            depth + 1,
        )?;
    }
    stack.pop();
    out.push(frag);
    Ok(())
}

fn matches_any_root(norm_rel: &str, roots: &[String]) -> bool {
    roots.iter().any(|r| {
        let nr = normalize_rel_path(r);
        nr == "." || norm_rel == nr || norm_rel.starts_with(&format!("{nr}/"))
    })
}

pub fn load_git_baseline(
    project_root: &Path,
    arch_path: &Path,
    base_ref: &str,
) -> Result<(String, ArchSpec, ObservedSnapshot), StorageError> {
    let valid_ref = validate_git_ref(base_ref)?;
    let (repo_prefix, arch_git_path) =
        resolve_repo_paths_and_verify(project_root, arch_path, &valid_ref)?;
    let spec = load_git_arch_spec(project_root, &valid_ref, &repo_prefix, &arch_git_path)?;
    let snap = scan_git_tree_for_spec(project_root, &valid_ref, &repo_prefix, &spec)?;
    Ok((valid_ref, spec, snap))
}

pub fn load_git_file_text(
    project_root: &Path,
    git_ref: &str,
    rel_path: &str,
) -> Result<Option<String>, StorageError> {
    let valid_ref = validate_git_ref(git_ref)?;
    if !verify_commit_exists(project_root, &valid_ref) {
        return Ok(None);
    }
    let (_, repo_prefix) = resolve_repo_prefix(project_root)?;
    let git_path = join_git_path(&repo_prefix, rel_path);
    let spec = format!("{valid_ref}:{git_path}");
    let out = Command::new("git")
        .args(["-c", "core.quotepath=false"])
        .arg("-C")
        .arg(project_root)
        .args(["show", &spec])
        .output()
        .map_err(|e| StorageError::new(format!("Kunde inte köra git show: {e}")))?;
    if !out.status.success() {
        return Ok(None);
    }
    match String::from_utf8(out.stdout) {
        Ok(text) => Ok(Some(text)),
        Err(_) => Ok(None),
    }
}

pub(super) fn scan_git_tree_for_spec(
    project_root: &Path,
    valid_ref: &str,
    repo_prefix: &str,
    spec: &ArchSpec,
) -> Result<ObservedSnapshot, StorageError> {
    scan_git_tree_for_spec_with_canonical(
        project_root,
        valid_ref,
        repo_prefix,
        spec,
        &spec.canonical_blocks,
    )
}

pub(super) fn scan_git_tree_for_spec_with_canonical(
    project_root: &Path,
    valid_ref: &str,
    repo_prefix: &str,
    spec: &ArchSpec,
    effective_canonical: &[CanonicalBlockSpec],
) -> Result<ObservedSnapshot, StorageError> {
    let matcher = BlockMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;
    let exclude = ExcludeMatcher::new(spec).map_err(|e| StorageError::new(e.to_string()))?;
    let rules_hash = canonical_rules_hash(effective_canonical);
    let canonical_rules = if effective_canonical.is_empty() {
        None
    } else {
        Some(
            CanonicalCompiledRules::from_blocks(effective_canonical, &spec.meta.exclude_paths)
                .map_err(|e| StorageError::new(e.to_string()))?,
        )
    };
    let lang_flags = EnabledLangs::from_spec(&spec.meta.languages);

    let tree_raw = run_git_bytes(project_root, &["ls-tree", "-r", "-z", "--name-only", valid_ref])?;
    let mut targets: Vec<(String, String, Option<&'static str>)> = Vec::new();
    let mut csproj_targets: Vec<(String, String)> = Vec::new();
    for entry in tree_raw.split(|&b| b == 0).filter(|s| !s.is_empty()) {
        let Ok(git_path) = std::str::from_utf8(entry) else {
            continue;
        };
        let norm_rel = if repo_prefix.is_empty() {
            normalize_rel_path(git_path)
        } else if let Some(rel) = strip_prefix_ci(git_path, repo_prefix) {
            normalize_rel_path(&rel)
        } else {
            continue;
        };
        if norm_rel.split('/').any(|s| IGNORED_DIRS.contains(&s))
            || is_pure_test_path(&norm_rel)
            || exclude.is_excluded(&norm_rel)
        {
            continue;
        }
        if lang_flags.cs && norm_rel.to_ascii_lowercase().ends_with(".csproj") {
            csproj_targets.push((norm_rel, git_path.to_string()));
            continue;
        }
        if !matches_any_root(&norm_rel, &spec.meta.roots) {
            continue;
        }
        let lang = detect_enabled_language(&norm_rel, &lang_flags);
        targets.push((norm_rel, git_path.to_string(), lang));
    }
    targets.sort_by(|a, b| a.0.cmp(&b.0));

    let mut files = batch_scan_git_blobs(
        project_root,
        valid_ref,
        &targets,
        &matcher,
        canonical_rules.as_ref(),
    )?;
    let cs_projects = load_git_cs_projects(project_root, valid_ref, &csproj_targets)?;
    if !cs_projects.is_empty() {
        apply_cs_projects_to_files(&mut files, &cs_projects);
    }
    Ok(ObservedSnapshot {
        schema_version: 1,
        scanner_version: OBSERVED_SCANNER_VERSION,
        project: spec.meta.project.clone(),
        files,
        docs: Vec::new(),
        unindexed_docs: Vec::new(),
        cs_projects,
        solutions: Vec::new(),
        test_files: Vec::new(),
        canonical_rules_hash: rules_hash,
    })
}

fn load_git_cs_projects(
    project_root: &Path,
    git_ref: &str,
    csproj_targets: &[(String, String)],
) -> Result<Vec<ObservedCsProject>, StorageError> {
    let mut out = Vec::with_capacity(csproj_targets.len());
    for (norm_rel, git_path) in csproj_targets {
        let text = git_show_text(project_root, git_ref, git_path)?;
        let info = parse_csproj_usings(norm_rel, &text);
        out.push(ObservedCsProject {
            path: info.path,
            dir: info.dir,
            size_bytes: 0,
            mtime_ns: 0,
            global_usings: info.global_usings,
            removed_usings: info.removed_usings,
            project_refs: info.project_refs,
        });
    }
    Ok(out)
}

fn batch_scan_git_blobs(
    project_root: &Path,
    git_ref: &str,
    targets: &[(String, String, Option<&'static str>)],
    matcher: &BlockMatcher,
    canonical: Option<&CanonicalCompiledRules>,
) -> Result<Vec<crate::schema::ObservedFile>, StorageError> {
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let mut child = Command::new("git")
        .arg("-C")
        .arg(project_root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| StorageError::new(format!("Kunde inte starta git cat-file: {e}")))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| StorageError::new("Kunde inte öppna stdin till git cat-file."))?;
    let specs: Vec<String> = targets
        .iter()
        .map(|(_, gp, _)| format!("{git_ref}:{gp}\n"))
        .collect();
    let writer = std::thread::spawn(move || -> std::io::Result<()> {
        for line in specs {
            stdin.write_all(line.as_bytes())?;
        }
        drop(stdin);
        Ok(())
    });

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| StorageError::new("Kunde inte öppna stdout från git cat-file."))?;
    let out = match read_git_batch_entries(stdout, git_ref, targets, matcher, canonical) {
        Ok(v) => v,
        Err(err) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = writer.join();
            return Err(err);
        }
    };

    let write_res = writer
        .join()
        .map_err(|_| StorageError::new("Git-skrivtråd avbröts oväntat."))?;
    if let Err(err) = write_res {
        let _ = child.kill();
        let _ = child.wait();
        return Err(StorageError::new(format!("Kunde inte mata git cat-file: {err}")));
    }
    let status = child
        .wait()
        .map_err(|e| StorageError::new(format!("Kunde inte invänta git cat-file: {e}")))?;
    if !status.success() {
        return Err(StorageError::new("git cat-file avslutades med felkod."));
    }
    Ok(out)
}

fn read_git_batch_entries(
    stdout: std::process::ChildStdout,
    git_ref: &str,
    targets: &[(String, String, Option<&'static str>)],
    matcher: &BlockMatcher,
    canonical: Option<&CanonicalCompiledRules>,
) -> Result<Vec<crate::schema::ObservedFile>, StorageError> {
    let mut reader = BufReader::new(stdout);
    let mut out = Vec::with_capacity(targets.len());

    for (norm_rel, git_path, lang) in targets {
        let mut header = String::new();
        reader
            .read_line(&mut header)
            .map_err(|e| StorageError::new(format!("Läsfel från git cat-file: {e}")))?;
        let trimmed = header.trim_end_matches(['\r', '\n']);
        if trimmed.ends_with(" missing") || trimmed.is_empty() {
            return Err(StorageError::new(format!(
                "Git-objekt saknas för '{git_ref}:{git_path}': {trimmed}"
            )));
        }
        let size: usize = trimmed
            .rsplit(' ')
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| StorageError::new(format!("Oväntat git cat-file-svar: '{trimmed}'")))?;
        let mut buf = vec![0u8; size];
        reader
            .read_exact(&mut buf)
            .map_err(|e| StorageError::new(format!("Kunde inte läsa blob '{git_path}': {e}")))?;
        let mut lf = [0u8; 1];
        let _ = reader.read_exact(&mut lf);

        out.push(scan_bytes_to_observed(
            norm_rel,
            &buf,
            matcher.match_path(norm_rel),
            *lang,
            buf.len() as u64,
            0,
            canonical,
        ));
    }
    Ok(out)
}
