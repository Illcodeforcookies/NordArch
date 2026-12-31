use crate::analyzer::{InitDiscovery, InitDocCandidate};
use crate::scanner_cs::parse_csproj_usings;
use crate::schema::{
    is_safe_rel_path, normalize_rel_path, strip_utf8_bom, ArchSpec, ObservedCsProject, ObservedDoc,
    ObservedFile,
};
use std::collections::BTreeSet;
use std::path::Path;
use walkdir::WalkDir;

use super::storage_scan::{
    apply_cs_projects_to_files, detect_language_by_ext, is_ignored_dir, is_pure_test_path,
    join_rel_os_path, scan_bytes_to_observed,
};
use super::storage_write::{write_bytes_atomic, StorageError};

const MAX_HEADINGS_PER_DOC: usize = 12;
const MAX_INIT_DOCS: usize = 12;

pub fn write_arch_atomic(path: &Path, spec: &ArchSpec) -> Result<(), StorageError> {
    let json = spec
        .to_canonical_json()
        .map_err(|e| StorageError::new(e.to_string()))?;
    write_bytes_atomic(path, json.as_bytes())
}

pub fn observe_spec_docs(project_root: &Path, spec: &ArchSpec) -> Vec<ObservedDoc> {
    spec.docs
        .iter()
        .map(|doc| {
            let norm = normalize_rel_path(&doc.path);
            if !is_safe_rel_path(&doc.path) {
                return ObservedDoc {
                    path: norm,
                    exists: false,
                    ..ObservedDoc::default()
                };
            }
            let full = join_rel_os_path(project_root, &norm);
            let Ok(raw) = std::fs::read_to_string(&full) else {
                return ObservedDoc {
                    path: norm,
                    exists: false,
                    ..ObservedDoc::default()
                };
            };
            let clean = strip_utf8_bom(&raw);
            let lines = clean.lines().count();
            let headings = extract_markdown_headings(clean, MAX_HEADINGS_PER_DOC);
            let mentioned_paths = extract_backtick_code_paths(clean);
            ObservedDoc {
                path: norm,
                exists: true,
                lines,
                headings,
                mentioned_paths,
            }
        })
        .collect()
}

pub fn discover_init_inputs(
    project_root: &Path,
    project_override: Option<&str>,
) -> Result<InitDiscovery, StorageError> {
    if !project_root.is_dir() {
        return Err(StorageError::new(format!(
            "Projektrot finns inte eller är inte en mapp: {}",
            project_root.display()
        )));
    }

    let project = derive_project_name(project_root, project_override);
    let mut files: Vec<ObservedFile> = Vec::new();
    let mut langs: BTreeSet<&'static str> = BTreeSet::new();
    let mut root_dirs: BTreeSet<String> = BTreeSet::new();
    let mut has_root_level_src = false;
    let mut doc_paths: BTreeSet<String> = BTreeSet::new();
    let mut cs_projects: Vec<ObservedCsProject> = Vec::new();

    let walker = WalkDir::new(project_root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_ignored_dir(e));

    for entry in walker {
        let entry = entry.map_err(|e| {
            StorageError::new(format!("Fel vid läsning av {}: {e}", project_root.display()))
        })?;
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(project_root) else {
            continue;
        };
        let norm_rel = normalize_rel_path(&rel.to_string_lossy());
        if is_init_doc_candidate(&norm_rel) {
            doc_paths.insert(norm_rel);
            continue;
        }
        if is_pure_test_path(&norm_rel) {
            continue;
        }
        if norm_rel.to_ascii_lowercase().ends_with(".csproj") {
            if let Ok(raw) = std::fs::read_to_string(entry.path()) {
                let info = parse_csproj_usings(&norm_rel, &raw);
                cs_projects.push(ObservedCsProject {
                    path: info.path,
                    dir: info.dir,
                    size_bytes: 0,
                    mtime_ns: 0,
                    global_usings: info.global_usings,
                    removed_usings: info.removed_usings,
                    project_refs: info.project_refs,
                });
            }
            continue;
        }

        let lang = detect_language_by_ext(&norm_rel);
        let Some(lang_str) = lang else {
            continue;
        };

        langs.insert(if lang_str == "axaml" { "csharp" } else { lang_str });
        if let Some((top, _)) = norm_rel.split_once('/') {
            root_dirs.insert(top.to_string());
        } else {
            has_root_level_src = true;
        }

        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let bytes = std::fs::read(entry.path()).map_err(|e| {
            StorageError::new(format!("Kunde inte läsa fil {}: {e}", entry.path().display()))
        })?;
        let observed = scan_bytes_to_observed(
            &norm_rel,
            &bytes,
            None,
            Some(lang_str),
            size_bytes,
            0,
            None,
        );
        files.push(observed);
    }

    if !cs_projects.is_empty() {
        apply_cs_projects_to_files(&mut files, &cs_projects);
    }

    let roots = if has_root_level_src || root_dirs.is_empty() {
        vec![".".to_string()]
    } else {
        root_dirs.into_iter().collect()
    };

    let mut docs = Vec::new();
    for doc_rel in doc_paths.into_iter().take(MAX_INIT_DOCS) {
        let full = join_rel_os_path(project_root, &doc_rel);
        let Ok(raw) = std::fs::read_to_string(&full) else {
            continue;
        };
        let (title, summary) = extract_doc_title_and_summary(&doc_rel, strip_utf8_bom(&raw));
        docs.push(InitDocCandidate {
            path: doc_rel,
            title,
            summary,
        });
    }

    Ok(InitDiscovery {
        project,
        languages: langs.into_iter().map(str::to_string).collect(),
        roots,
        files,
        docs,
    })
}

fn derive_project_name(project_root: &Path, override_name: Option<&str>) -> String {
    if let Some(name) = override_name.map(str::trim).filter(|s| !s.is_empty()) {
        return name.to_string();
    }
    let canon = std::fs::canonicalize(project_root).unwrap_or_else(|_| {
        std::env::current_dir()
            .map(|cwd| cwd.join(project_root))
            .unwrap_or_else(|_| project_root.to_path_buf())
    });
    canon
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Project")
        .to_string()
}

fn is_init_doc_candidate(norm_rel: &str) -> bool {
    if norm_rel.eq_ignore_ascii_case("readme.md") {
        return true;
    }
    if !norm_rel.to_ascii_lowercase().ends_with(".md") {
        return false;
    }
    let depth = norm_rel.split('/').count();
    (norm_rel.starts_with("docs/") && depth == 2)
        || (norm_rel.starts_with("docs/onepage/") && depth == 3)
}

fn extract_markdown_headings(raw: &str, limit: usize) -> Vec<String> {
    let mut headings = Vec::new();
    let mut in_fence = false;
    for line in raw.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let heading_text = trimmed
            .strip_prefix("### ")
            .or_else(|| trimmed.strip_prefix("## "))
            .or_else(|| trimmed.strip_prefix("# "));
        if let Some(text) = heading_text {
            let clean = text.trim();
            if !clean.is_empty() {
                headings.push(clean.to_string());
                if headings.len() >= limit {
                    break;
                }
            }
        }
    }
    headings
}

fn extract_doc_title_and_summary(rel_path: &str, raw: &str) -> (String, String) {
    let mut title: Option<String> = None;
    let mut summary: Option<String> = None;
    let mut in_fence = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.is_empty() || trimmed == "---" {
            continue;
        }
        if title.is_none() {
            if let Some(h1) = trimmed.strip_prefix("# ") {
                let t = h1.trim();
                if !t.is_empty() {
                    title = Some(t.to_string());
                    continue;
                }
            }
        }
        if trimmed.starts_with('#') || trimmed.starts_with('|') || trimmed.starts_with("<!--") {
            continue;
        }
        if summary.is_none() {
            let clean = trimmed
                .trim_start_matches('>')
                .trim_start_matches('-')
                .trim_start_matches('*')
                .trim();
            if !clean.is_empty() {
                summary = Some(truncate_chars(clean, 120));
            }
        }
        if title.is_some() && summary.is_some() {
            break;
        }
    }

    let final_title = title.unwrap_or_else(|| {
        rel_path
            .rsplit('/')
            .next()
            .unwrap_or(rel_path)
            .to_string()
    });
    let final_summary = summary.unwrap_or_else(|| format!("Dokument ({rel_path})"));
    (final_title, final_summary)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn extract_backtick_code_paths(markdown: &str) -> Vec<String> {
    const CODE_EXTS: &[&str] = &[
        ".rs", ".py", ".cs", ".axaml", ".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs",
    ];
    let mut out = BTreeSet::new();
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let mut rest = line;
        while let Some((_, after)) = rest.split_once('`') {
            let Some((token, tail)) = after.split_once('`') else {
                break;
            };
            rest = tail;
            let cand = token
                .trim()
                .split([':', '#'])
                .next()
                .unwrap_or("")
                .trim();
            if !cand.contains('/')
                || cand.contains('*')
                || cand.contains(' ')
                || cand.contains('<')
                || cand.contains('{')
                || !is_safe_rel_path(cand)
            {
                continue;
            }
            let lower = cand.to_ascii_lowercase();
            if CODE_EXTS.iter().any(|ext| lower.ends_with(ext)) {
                out.insert(normalize_rel_path(cand));
            }
        }
    }
    out.into_iter().collect()
}
