use super::analyzer_types::{ArchitectureAnalysis, BlockTestLink, TestMatchKind};
use crate::schema::{normalize_rel_path, ObservedFile, ObservedTestFile};
use std::collections::{BTreeMap, BTreeSet};

const GENERIC_STEMS: &[&str] = &[
    "lib", "mod", "main", "index", "__init__", "__main__", "app", "program", "types", "utils",
    "common", "helpers", "test", "tests", "spec", "init",
];

const GENERIC_SYMBOLS: &[&str] = &[
    "main", "init", "setup", "run", "start", "stop", "open", "close", "read", "write", "load",
    "save", "parse", "format", "render", "update", "reset", "clear", "check", "build", "create",
    "delete", "new", "default", "from", "into", "clone", "copy", "test", "Error", "Result",
    "Config", "Options", "State", "Context", "Handler", "Service", "Client", "Server", "App",
    "Main", "Index", "Props",
];

struct BlockTestProfile {
    block_id: String,
    block_id_lower: String,
    stems: BTreeSet<String>,
    module_paths: BTreeSet<String>,
    cs_namespaces: BTreeSet<String>,
    pub_symbols: BTreeSet<String>,
}

pub fn compute_block_tests(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
) -> BTreeMap<String, Vec<BlockTestLink>> {
    let mut normalized_tests: BTreeMap<String, &ObservedTestFile> = BTreeMap::new();
    for tf in test_files {
        let norm = normalize_rel_path(&tf.path);
        normalized_tests.insert(norm, tf);
    }

    let (profiles, symbol_owner_count) = build_block_profiles(analysis);
    let mut best_matches: BTreeMap<(String, String), (TestMatchKind, usize)> = BTreeMap::new();

    // 1. MatrixDeclared (högsta prioritet)
    for matrix in &analysis.spec.matrices {
        for cell in matrix.cells.values() {
            let Some(raw_test) = cell.test.as_deref() else {
                continue;
            };
            let trimmed = raw_test.trim();
            if trimmed.is_empty() {
                continue;
            }
            let path_part = trimmed.split("::").next().unwrap_or(trimmed);
            let norm = normalize_rel_path(path_part);
            let lines = normalized_tests
                .get(&norm)
                .map(|tf| tf.lines)
                .unwrap_or(0);
            record_match(
                &mut best_matches,
                &cell.owner,
                &norm,
                TestMatchKind::MatrixDeclared,
                lines,
            );
        }
    }

    // 2-4. ImportMatch, SymbolMatch, NameMatch
    for (norm_path, tf) in &normalized_tests {
        let parsed_imports: Vec<ParsedImport> =
            tf.imports.iter().map(|imp| parse_import(imp)).collect();
        let ref_set: BTreeSet<&str> = tf.refs.iter().map(String::as_str).collect();
        let cleaned_name = extract_cleaned_test_stem(norm_path);

        for profile in &profiles {
            if matches_imports(profile, &parsed_imports) {
                record_match(
                    &mut best_matches,
                    &profile.block_id,
                    norm_path,
                    TestMatchKind::ImportMatch,
                    tf.lines,
                );
                continue;
            }
            if matches_symbols(profile, &ref_set, &symbol_owner_count) {
                record_match(
                    &mut best_matches,
                    &profile.block_id,
                    norm_path,
                    TestMatchKind::SymbolMatch,
                    tf.lines,
                );
                continue;
            }
            if let Some(ref stem) = cleaned_name {
                if matches_name(profile, stem) {
                    record_match(
                        &mut best_matches,
                        &profile.block_id,
                        norm_path,
                        TestMatchKind::NameMatch,
                        tf.lines,
                    );
                }
            }
        }
    }

    let mut result: BTreeMap<String, Vec<BlockTestLink>> = BTreeMap::new();
    for ((block_id, path), (match_kind, lines)) in best_matches {
        result.entry(block_id).or_default().push(BlockTestLink {
            path,
            match_kind,
            lines,
        });
    }
    for links in result.values_mut() {
        links.sort_by(|a, b| (a.match_kind, &a.path).cmp(&(b.match_kind, &b.path)));
    }
    result
}

fn record_match(
    best_matches: &mut BTreeMap<(String, String), (TestMatchKind, usize)>,
    block_id: &str,
    path: &str,
    kind: TestMatchKind,
    lines: usize,
) {
    let key = (block_id.to_string(), path.to_string());
    best_matches
        .entry(key)
        .and_modify(|(existing_kind, existing_lines)| {
            if kind < *existing_kind {
                *existing_kind = kind;
            }
            if lines > *existing_lines {
                *existing_lines = lines;
            }
        })
        .or_insert((kind, lines));
}

fn build_block_profiles(
    analysis: &ArchitectureAnalysis,
) -> (Vec<BlockTestProfile>, BTreeMap<String, usize>) {
    let mut files_by_block: BTreeMap<&str, Vec<&ObservedFile>> = BTreeMap::new();
    for f in &analysis.files {
        if let Some(bid) = f.block_id.as_deref() {
            files_by_block.entry(bid).or_default().push(f);
        }
    }

    let mut profiles = Vec::with_capacity(analysis.spec.blocks.len());
    let mut symbol_owner_count: BTreeMap<String, usize> = BTreeMap::new();

    for block in &analysis.spec.blocks {
        let mut stems = BTreeSet::new();
        let mut module_paths = BTreeSet::new();
        let mut cs_namespaces = BTreeSet::new();
        let mut pub_symbols: BTreeSet<String> = block.symbols.iter().cloned().collect();

        if let Some(files) = files_by_block.get(block.id.as_str()) {
            for f in files {
                collect_file_path_signals(&f.path, &mut stems, &mut module_paths);
                for m in &f.modules {
                    if m.path_attr.as_deref() == Some("cs_ns") && !m.name.is_empty() {
                        cs_namespaces.insert(m.name.to_ascii_lowercase());
                    }
                }
                for c in &f.contracts {
                    if !c.name.is_empty() {
                        pub_symbols.insert(c.name.clone());
                    }
                }
                for s in &f.symbols {
                    if !s.is_empty() {
                        pub_symbols.insert(s.clone());
                    }
                }
            }
        }

        for sym in &pub_symbols {
            *symbol_owner_count.entry(sym.clone()).or_insert(0) += 1;
        }

        profiles.push(BlockTestProfile {
            block_id: block.id.clone(),
            block_id_lower: block.id.to_ascii_lowercase(),
            stems,
            module_paths,
            cs_namespaces,
            pub_symbols,
        });
    }

    (profiles, symbol_owner_count)
}

fn collect_file_path_signals(
    path: &str,
    stems: &mut BTreeSet<String>,
    module_paths: &mut BTreeSet<String>,
) {
    let norm = normalize_rel_path(path);
    let lower = norm.to_ascii_lowercase();
    let without_ext = strip_source_extensions(&lower);
    let stripped_root = strip_common_root_prefix(without_ext);
    if !stripped_root.is_empty() {
        module_paths.insert(stripped_root.to_string());
        module_paths.insert(stripped_root.replace('/', "."));
        module_paths.insert(stripped_root.replace('/', "::"));
    }

    let parts: Vec<&str> = without_ext.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(&file_stem) = parts.last() {
        if !GENERIC_STEMS.contains(&file_stem) && file_stem.chars().count() >= 3 {
            stems.insert(file_stem.to_string());
        } else if parts.len() >= 2 {
            let parent = parts[parts.len() - 2];
            if !GENERIC_STEMS.contains(&parent)
                && !matches!(parent, "src" | "lib" | "app")
                && parent.chars().count() >= 3
            {
                stems.insert(parent.to_string());
            }
        }
    }

    // Katalogsökvägar (t.ex. MyApp/Domain/Order.cs -> myapp.domain)
    if parts.len() >= 2 {
        let dir_parts = &parts[..parts.len() - 1];
        let dir_slash = dir_parts.join("/");
        let dir_clean = strip_common_root_prefix(&dir_slash);
        if !dir_clean.is_empty() && dir_clean.contains('/') {
            module_paths.insert(dir_clean.to_string());
            module_paths.insert(dir_clean.replace('/', "."));
        }
    }

    // Rust/TS workspace-paket: crates/<crate>/src/<rest> -> <crate>::<rest>
    if let Some(src_idx) = parts.iter().position(|&p| p == "src") {
        if src_idx >= 1 && src_idx + 1 < parts.len() {
            let crate_name = parts[src_idx - 1];
            let tail = parts[src_idx + 1..].join("/");
            if !crate_name.is_empty() && !tail.is_empty() {
                let crate_mod = format!("{crate_name}/{tail}");
                module_paths.insert(crate_mod.clone());
                module_paths.insert(crate_mod.replace('/', "."));
                module_paths.insert(crate_mod.replace('/', "::"));
                if let Some((dir_tail, _)) = tail.rsplit_once('/') {
                    if !dir_tail.is_empty() {
                        let crate_dir = format!("{crate_name}/{dir_tail}");
                        module_paths.insert(crate_dir.clone());
                        module_paths.insert(crate_dir.replace('/', "."));
                        module_paths.insert(crate_dir.replace('/', "::"));
                    }
                }
            }
        }
    }
}

struct ParsedImport {
    normalized_slash: String,
    normalized_dot: String,
    segments: Vec<String>,
}

fn parse_import(raw: &str) -> ParsedImport {
    let mut s = raw.trim();
    for prefix in [
        "global_using::",
        "global_static::",
        "global_alias::",
        "csproj_using::",
        "csproj_static::",
        "csproj_alias::",
        "using::",
        "static::",
        "alias::",
        "ref::",
        "type::",
        "call::",
        "using ",
        "from ",
        "import ",
        "use ",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim();
            break;
        }
    }
    if let Some((_, rhs)) = s.split_once('=') {
        let trimmed = rhs.trim();
        if !trimmed.is_empty() {
            s = trimmed;
        }
    }
    if let Some((before_import, _)) = s.split_once(" import ") {
        s = before_import.trim();
    }
    if let Some((before_as, _)) = s.split_once(" as ") {
        s = before_as.trim();
    }
    s = s.trim_end_matches(';').trim();
    s = s.trim_matches(|c| c == '"' || c == '\'');

    let owned = s.replace('\\', "/");
    let mut rel = owned.as_str();
    while let Some(rest) = rel
        .strip_prefix("../")
        .or_else(|| rel.strip_prefix("./"))
        .or_else(|| rel.strip_prefix('.'))
    {
        rel = rest;
    }
    let lower = rel.to_ascii_lowercase();
    let no_ext = strip_source_extensions(&lower);
    let cleaned = strip_common_root_prefix(no_ext);

    let normalized_slash = cleaned.replace("::", "/").replace('.', "/");
    let normalized_dot = cleaned.replace("::", ".").replace('/', ".");
    let segments: Vec<String> = normalized_slash
        .split('/')
        .map(str::trim)
        .filter(|seg| !seg.is_empty() && *seg != "*")
        .map(str::to_string)
        .collect();

    ParsedImport {
        normalized_slash,
        normalized_dot,
        segments,
    }
}

fn matches_imports(profile: &BlockTestProfile, imports: &[ParsedImport]) -> bool {
    for imp in imports {
        if imp.segments.is_empty() {
            continue;
        }
        for ns in &profile.cs_namespaces {
            if imp.normalized_dot == *ns
                || imp
                    .normalized_dot
                    .strip_prefix(ns.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
            {
                return true;
            }
        }
        if profile.module_paths.contains(&imp.normalized_slash)
            || profile.module_paths.contains(&imp.normalized_dot)
        {
            return true;
        }
        for seg in &imp.segments {
            if seg.chars().count() < 3 || GENERIC_STEMS.contains(&seg.as_str()) {
                continue;
            }
            if *seg == profile.block_id_lower {
                return true;
            }
            if seg.chars().count() >= 4 && profile.stems.contains(seg) {
                return true;
            }
        }
    }
    false
}

fn matches_symbols(
    profile: &BlockTestProfile,
    ref_set: &BTreeSet<&str>,
    symbol_owner_count: &BTreeMap<String, usize>,
) -> bool {
    let mut matched = 0usize;
    for sym in &profile.pub_symbols {
        if sym.chars().count() < 4 || GENERIC_SYMBOLS.contains(&sym.as_str()) {
            continue;
        }
        if !ref_set.contains(sym.as_str()) {
            continue;
        }
        if sym.chars().count() >= 8 && symbol_owner_count.get(sym) == Some(&1) {
            return true;
        }
        matched += 1;
        if matched >= 2 {
            return true;
        }
    }
    false
}

fn matches_name(profile: &BlockTestProfile, cleaned_stem: &str) -> bool {
    if cleaned_stem.chars().count() < 4 || GENERIC_STEMS.contains(&cleaned_stem) {
        return false;
    }
    if cleaned_stem == profile.block_id_lower {
        return true;
    }
    profile
        .stems
        .iter()
        .any(|stem| stem.chars().count() >= 4 && stem == cleaned_stem)
}

fn extract_cleaned_test_stem(norm_path: &str) -> Option<String> {
    let fname = norm_path.rsplit('/').next().unwrap_or(norm_path);
    let lower = fname.to_ascii_lowercase();
    let mut stem = strip_source_extensions(&lower);
    for dot_suffix in [".test", ".spec", ".tests"] {
        if let Some(rest) = stem.strip_suffix(dot_suffix) {
            stem = rest;
        }
    }
    for prefix in ["test_", "tests_", "spec_"] {
        if let Some(rest) = stem.strip_prefix(prefix) {
            stem = rest;
            break;
        }
    }
    for suffix in ["_tests", "_test", "_spec"] {
        if let Some(rest) = stem.strip_suffix(suffix) {
            stem = rest;
            break;
        }
    }
    for bare_suffix in ["tests", "test", "spec"] {
        if let Some(rest) = stem.strip_suffix(bare_suffix) {
            if rest.chars().count() >= 4 {
                stem = rest;
                break;
            }
        }
    }
    let trimmed = stem.trim_matches('_');
    if trimmed.chars().count() >= 4 {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn strip_source_extensions(path: &str) -> &str {
    let mut cur = path;
    for ext in [
        ".axaml.cs",
        ".d.ts",
        ".rs",
        ".py",
        ".ts",
        ".tsx",
        ".js",
        ".jsx",
        ".mjs",
        ".cjs",
        ".cs",
        ".axaml",
    ] {
        if let Some(rest) = cur.strip_suffix(ext) {
            cur = rest;
            break;
        }
    }
    cur
}

fn strip_common_root_prefix(path: &str) -> &str {
    let mut cur = path;
    for prefix in ["src/", "lib/", "app/"] {
        if let Some(rest) = cur.strip_prefix(prefix) {
            cur = rest;
            break;
        }
    }
    cur
}
