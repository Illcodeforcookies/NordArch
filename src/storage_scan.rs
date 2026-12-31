use crate::analyzer::{CanonicalCompiledRules, ExcludeMatcher};
use crate::scanner_cs::{parse_sln_projects, scan_axaml_source, scan_csharp_source};
use crate::scanner_py::scan_python_source;
use crate::scanner_rs::scan_rust_source;
use crate::scanner_sql::scan_sql_source;
use crate::scanner_ts::scan_ts_source;
use crate::schema::{
    normalize_rel_path, ModuleDecl, ObservedCsProject, ObservedFile, ObservedSolution,
    ObservedTestFile,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::{DirEntry, WalkDir};

pub(super) const IGNORED_DIRS: &[&str] = &[
    ".git", "target", "node_modules", ".venv", "venv", "__pycache__",
    ".nordarch", "dist", "build", "bin", "obj", ".pytest_cache",
];

pub(super) fn scan_bytes_to_observed(
    rel_path: &str,
    bytes: &[u8],
    block_id: Option<String>,
    lang: Option<&str>,
    size_bytes: u64,
    mtime_ns: u128,
    canonical: Option<&CanonicalCompiledRules>,
) -> ObservedFile {
    let lines = count_bytes_lines(bytes);

    let Some(lang_str) = lang else {
        let canonical_hits = canonical
            .filter(|c| !c.is_empty())
            .and_then(|c| std::str::from_utf8(bytes).ok().map(|s| c.scan_file_source(rel_path, None, s)))
            .unwrap_or_default();
        return ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: None,
            size_bytes,
            mtime_ns,
            canonical_hits,
            ..ObservedFile::default()
        };
    };

    let Ok(source) = std::str::from_utf8(bytes) else {
        return ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: Some(lang_str.to_string()),
            size_bytes,
            mtime_ns,
            parse_error: Some("Ogiltig UTF-8 i källfil".to_string()),
            ..ObservedFile::default()
        };
    };

    let canonical_hits = canonical
        .filter(|c| !c.is_empty())
        .map(|c| c.scan_file_source(rel_path, Some(lang_str), source))
        .unwrap_or_default();

    let scanned = match lang_str {
        "python" => scan_python_source(rel_path, source),
        "rust" => scan_rust_source(rel_path, source),
        "csharp" => scan_csharp_source(rel_path, source),
        "axaml" => scan_axaml_source(rel_path, source),
        "sql" => scan_sql_source(rel_path, source),
        "typescript" | "javascript" => scan_ts_source(rel_path, source),
        _ => unreachable!(),
    };

    match scanned {
        Ok(res) => ObservedFile {
            path: res.path,
            lines,
            block_id,
            language: Some(res.language),
            size_bytes,
            mtime_ns,
            imports: res.imports,
            reexports: res.reexports,
            modules: res.modules,
            symbols: res.symbols,
            contracts: res.contracts,
            functions: res.functions,
            refs: res.refs,
            state_signals: res.state_signals,
            canonical_hits,
            ignored_test_items: res.ignored_test_items,
            parse_error: None,
        },
        Err(err) => ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: Some(lang_str.to_string()),
            size_bytes,
            mtime_ns,
            canonical_hits,
            parse_error: Some(err.message),
            ..ObservedFile::default()
        },
    }
}

pub(super) struct EnabledLangs {
    py: bool,
    rs: bool,
    pub(super) cs: bool,
    sql: bool,
    ts: bool,
    js: bool,
}

impl EnabledLangs {
    pub(super) fn from_spec(langs: &[String]) -> Self {
        if langs.is_empty() {
            return Self { py: true, rs: true, cs: true, sql: true, ts: true, js: true };
        }
        let has = |keys: &[&str]| {
            langs.iter().any(|l| keys.iter().any(|k| l.eq_ignore_ascii_case(k)))
        };
        Self {
            py: has(&["python", "py"]),
            rs: has(&["rust", "rs"]),
            cs: has(&["csharp", "c#", "cs"]),
            sql: has(&["sql", "sqlite", "postgres", "postgresql"]),
            ts: has(&["typescript", "ts"]),
            js: has(&["javascript", "js"]),
        }
    }
}

pub(super) fn detect_enabled_language(rel_path: &str, flags: &EnabledLangs) -> Option<&'static str> {
    let lower = rel_path.to_ascii_lowercase();
    if flags.py && lower.ends_with(".py") {
        Some("python")
    } else if flags.rs && lower.ends_with(".rs") {
        Some("rust")
    } else if flags.cs && lower.ends_with(".cs") {
        Some("csharp")
    } else if flags.cs && lower.ends_with(".axaml") {
        Some("axaml")
    } else if flags.sql && lower.ends_with(".sql") {
        Some("sql")
    } else if flags.ts && has_any_suffix(&lower, &[".ts", ".tsx", ".mts", ".cts"]) {
        Some("typescript")
    } else if flags.js && has_any_suffix(&lower, &[".js", ".jsx", ".mjs", ".cjs"]) {
        Some("javascript")
    } else {
        None
    }
}

fn has_any_suffix(s: &str, exts: &[&str]) -> bool {
    exts.iter().any(|e| s.ends_with(e))
}

pub(super) fn detect_language_by_ext(norm_rel: &str) -> Option<&'static str> {
    detect_enabled_language(norm_rel, &EnabledLangs::from_spec(&[]))
}

pub(super) fn is_pure_test_path(norm_rel: &str) -> bool {
    let lower = norm_rel.to_ascii_lowercase();
    if lower.starts_with("tests/")
        || lower.contains("/tests/")
        || lower.starts_with("__tests__/")
        || lower.contains("/__tests__/")
    {
        return true;
    }
    let parts: Vec<&str> = lower.split('/').collect();
    if parts.len() > 1
        && parts[..parts.len() - 1]
            .iter()
            .any(|seg| seg.ends_with(".tests") || seg.ends_with(".test"))
    {
        return true;
    }
    if let Some(fname) = parts.last() {
        for ext in [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"] {
            if let Some(stem) = fname.strip_suffix(ext) {
                if stem.ends_with(".test") || stem.ends_with(".spec") {
                    return true;
                }
            }
        }
    }
    false
}

pub(super) fn join_rel_os_path(base: &Path, norm_rel: &str) -> PathBuf {
    if norm_rel == "." {
        return base.to_path_buf();
    }
    let mut out = base.to_path_buf();
    for seg in norm_rel.split('/').filter(|s| !s.is_empty() && *s != ".") {
        out.push(seg);
    }
    out
}

pub(super) fn is_excluded_dir_entry(
    project_root: &Path,
    entry: &DirEntry,
    exclude: &ExcludeMatcher,
) -> bool {
    if exclude.is_empty() || entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Ok(rel) = entry.path().strip_prefix(project_root) else {
        return false;
    };
    let norm = normalize_rel_path(&rel.to_string_lossy());
    exclude.is_excluded_dir(&norm)
}

pub(super) fn is_ignored_dir(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    IGNORED_DIRS.contains(&name)
}

pub(super) fn count_bytes_lines(bytes: &[u8]) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.lines().count(),
        Err(_) => bytes.iter().filter(|&&b| b == b'\n').count(),
    }
}

pub(super) fn apply_cs_projects_to_files(
    files: &mut [ObservedFile],
    cs_projects: &[ObservedCsProject],
) {
    for file in files.iter_mut() {
        let is_csharp = file.language.as_deref() == Some("csharp")
            || (file.language.is_none() && file.path.to_ascii_lowercase().ends_with(".cs"));
        if !is_csharp {
            continue;
        }
        file.modules
            .retain(|m| m.path_attr.as_deref() != Some("cs_proj"));
        file.imports.retain(|imp| {
            !imp.starts_with("csproj_using::")
                && !imp.starts_with("csproj_static::")
                && !imp.starts_with("csproj_alias::")
        });

        let best = cs_projects
            .iter()
            .filter(|p| p.dir == "." || file.path.starts_with(&format!("{}/", p.dir)))
            .max_by(|a, b| {
                let al = if a.dir == "." { 0 } else { a.dir.len() };
                let bl = if b.dir == "." { 0 } else { b.dir.len() };
                al.cmp(&bl).then_with(|| b.path.cmp(&a.path))
            });

        if let Some(proj) = best {
            file.modules.push(ModuleDecl {
                name: proj.dir.clone(),
                is_pub: false,
                path_attr: Some("cs_proj".to_string()),
            });
            for g in &proj.global_usings {
                if !is_removed_csproj_using(g, &proj.removed_usings) {
                    file.imports.push(g.clone());
                }
            }
            file.modules.sort();
            file.modules.dedup();
            file.imports.sort();
            file.imports.dedup();
        }
    }
}

fn is_removed_csproj_using(imp: &str, removed: &[String]) -> bool {
    if let Some(ns) = imp
        .strip_prefix("csproj_using::")
        .or_else(|| imp.strip_prefix("csproj_static::"))
    {
        return removed.iter().any(|r| r == ns);
    }
    if let Some(al) = imp.strip_prefix("csproj_alias::") {
        if let Some((alias, target)) = al.split_once('=') {
            return removed.iter().any(|r| r == alias || r == target);
        }
    }
    false
}

pub(super) fn load_solutions_in_root(
    project_root: &Path,
    lang_flags: &EnabledLangs,
    exclude: &ExcludeMatcher,
) -> Vec<ObservedSolution> {
    if !lang_flags.cs {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(project_root) else {
        return Vec::new();
    };
    let mut sln_paths: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let is_sln = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("sln"));
        if is_sln {
            if let Ok(rel) = p.strip_prefix(project_root) {
                let norm = normalize_rel_path(&rel.to_string_lossy());
                if !exclude.is_excluded(&norm) {
                    sln_paths.push(norm);
                }
            }
        }
    }
    sln_paths.sort();
    let mut out = Vec::new();
    for rel in sln_paths {
        let full = project_root.join(&rel);
        if let Ok(raw) = std::fs::read_to_string(&full) {
            let info = parse_sln_projects(&rel, &raw);
            out.push(ObservedSolution {
                path: info.path,
                name: info.name,
                projects: info
                    .projects
                    .into_iter()
                    .filter(|p| !exclude.is_excluded(&p.path))
                    .map(|p| p.path)
                    .collect(),
            });
        }
    }
    out
}

pub(super) fn load_project_test_files(
    project_root: &Path,
    roots: &[String],
    lang_flags: &EnabledLangs,
    exclude: &ExcludeMatcher,
    cached: &BTreeMap<String, ObservedTestFile>,
) -> (Vec<ObservedTestFile>, bool) {
    let mut scan_roots: BTreeSet<std::path::PathBuf> = BTreeSet::new();
    for rel in ["tests", "__tests__"] {
        let dir = project_root.join(rel);
        if dir.is_dir() {
            scan_roots.insert(dir);
        }
    }
    if let Ok(entries) = std::fs::read_dir(project_root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && is_named_test_dir(&p) {
                scan_roots.insert(p);
            }
        }
    }
    for container in ["crates", "packages", "src"] {
        let cdir = project_root.join(container);
        if let Ok(entries) = std::fs::read_dir(&cdir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                if is_named_test_dir(&p) {
                    scan_roots.insert(p.clone());
                }
                for sub in ["tests", "__tests__"] {
                    let sub_dir = p.join(sub);
                    if sub_dir.is_dir() {
                        scan_roots.insert(sub_dir);
                    }
                }
            }
        }
    }
    for r in roots {
        let norm = normalize_rel_path(r);
        let dir = if norm == "." {
            project_root.to_path_buf()
        } else {
            project_root.join(&norm)
        };
        if dir.is_dir() {
            if matches!(
                dir.file_name().and_then(|n| n.to_str()),
                Some("src" | "lib")
            ) {
                if let Some(parent) = dir.parent() {
                    for sub in ["tests", "__tests__"] {
                        let sib = parent.join(sub);
                        if sib.is_dir() {
                            scan_roots.insert(sib);
                        }
                    }
                }
            }
            scan_roots.insert(dir);
        }
    }

    let mut discovered: BTreeMap<String, (std::path::PathBuf, u64, u128)> = BTreeMap::new();
    for dir in scan_roots {
        if let Ok(rel) = dir.strip_prefix(project_root) {
            let dir_rel = normalize_rel_path(&rel.to_string_lossy());
            if dir_rel != "." && exclude.is_excluded_dir(&dir_rel) {
                continue;
            }
        }
        let walker = WalkDir::new(&dir)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !is_ignored_dir(e) && !is_excluded_dir_entry(project_root, e, exclude));
        for entry in walker.flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(rel) = entry.path().strip_prefix(project_root) else {
                continue;
            };
            let norm = normalize_rel_path(&rel.to_string_lossy());
            if exclude.is_excluded(&norm) || !is_pure_test_path(&norm) {
                continue;
            }
            if detect_enabled_language(&norm, lang_flags).is_none() {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let size_bytes = meta.len();
            let mtime_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            discovered.insert(norm, (entry.path().to_path_buf(), size_bytes, mtime_ns));
        }
    }

    let mut out = Vec::with_capacity(discovered.len());
    let mut dirty = false;
    let mut matched = 0usize;
    for (rel, (full, size_bytes, mtime_ns)) in discovered {
        let lang = detect_enabled_language(&rel, lang_flags);
        if let Some(prev) = cached.get(&rel) {
            if prev.size_bytes == size_bytes
                && prev.mtime_ns == mtime_ns
                && prev.language.as_deref() == lang
            {
                matched += 1;
                out.push(prev.clone());
                continue;
            }
        }
        dirty = true;
        let Ok(bytes) = std::fs::read(&full) else {
            continue;
        };
        let obs = scan_bytes_to_observed(&rel, &bytes, None, lang, size_bytes, mtime_ns, None);
        out.push(ObservedTestFile {
            path: obs.path,
            language: obs.language,
            lines: obs.lines,
            size_bytes,
            mtime_ns,
            imports: obs.imports,
            refs: obs.refs,
        });
    }
    if matched != cached.len() {
        dirty = true;
    }
    (out, dirty)
}

fn is_named_test_dir(dir: &Path) -> bool {
    let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower == "tests"
        || lower == "__tests__"
        || lower.ends_with(".tests")
        || lower.ends_with(".test")
}
