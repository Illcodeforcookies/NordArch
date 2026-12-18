use crate::schema::{normalize_rel_path, DocSpec, ObservedFile};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct DraftBlock {
    pub(super) id: String,
    pub(super) paths: Vec<String>,
    pub(super) facade: Option<String>,
    pub(super) symbols: Vec<String>,
    pub(super) file_count: usize,
    pub(super) is_entry_hint: bool,
}

fn has_entry_token(id: &str) -> bool {
    id.split(['_', '-']).any(|tok| {
        matches!(
            tok,
            "app"
                | "desktop"
                | "ui"
                | "cli"
                | "main"
                | "bin"
                | "api"
                | "admin"
                | "web"
                | "gui"
                | "view"
                | "views"
                | "server"
                | "dashboard"
                | "briefing"
                | "frontend"
                | "demo"
        ) || tok.ends_with("ui")
            || tok.ends_with("admin")
    })
}

pub(super) fn build_draft_blocks(files: &[ObservedFile]) -> Vec<DraftBlock> {
    if files.is_empty() {
        return vec![DraftBlock {
            id: "main".to_string(),
            paths: vec!["src/**".to_string()],
            facade: None,
            symbols: Vec::new(),
            file_count: 0,
            is_entry_hint: true,
        }];
    }

    let mut drafts = Vec::new();
    let mut used_ids = BTreeSet::new();
    let mut remaining: Vec<&ObservedFile> = files.iter().collect();

    // Steg A: Rust workspace crates (grupperas även i blandprojekt med C#/JS)
    let crate_prefixes: BTreeSet<String> = remaining
        .iter()
        .filter(|f| f.path.ends_with(".rs"))
        .filter_map(|f| crate_src_prefix(&f.path))
        .collect();
    let has_non_rs = remaining.iter().any(|f| !f.path.ends_with(".rs"));
    let group_rust_crates = crate_prefixes.len() > 1
        || (crate_prefixes.len() == 1
            && has_non_rs
            && crate_prefixes.iter().next().is_some_and(|p| p != "src"));
    if group_rust_crates {
        let mut by_prefix: BTreeMap<String, Vec<&ObservedFile>> = BTreeMap::new();
        let mut next_remaining = Vec::new();
        for f in remaining {
            if f.path.ends_with(".rs") {
                if let Some(prefix) = crate_src_prefix(&f.path).filter(|p| crate_prefixes.contains(p))
                {
                    by_prefix.entry(prefix).or_default().push(f);
                    continue;
                }
            }
            next_remaining.push(f);
        }
        remaining = next_remaining;
        for (prefix, group) in by_prefix {
            let raw_name = prefix
                .trim_end_matches("/src")
                .rsplit('/')
                .next()
                .unwrap_or("crate");
            let id = unique_slug(raw_name, &mut used_ids);
            let is_entry = has_entry_token(&id);
            let facade = pick_facade(&group);
            let symbols = collect_top_symbols(&group, facade.as_deref());
            drafts.push(DraftBlock {
                id,
                paths: vec![format!("{prefix}/**/*.rs")],
                facade,
                symbols,
                file_count: group.len(),
                is_entry_hint: is_entry,
            });
        }
    }

    // Steg B: C#/Avalonia-projekt (flerprojekt eller tillsammans med andra språk)
    let cs_dirs: BTreeSet<String> = remaining
        .iter()
        .filter(|f| is_cs_or_axaml_path(&f.path))
        .filter_map(|f| cs_project_prefix(&f.path))
        .collect();
    if cs_dirs.len() > 1 || (cs_dirs.len() == 1 && !drafts.is_empty()) {
        let mut by_prefix: BTreeMap<String, Vec<&ObservedFile>> = BTreeMap::new();
        let mut next_remaining = Vec::new();
        for f in remaining {
            if is_cs_or_axaml_path(&f.path) || f.path.to_ascii_lowercase().ends_with(".sql") {
                if let Some(prefix) = cs_project_prefix(&f.path).filter(|p| cs_dirs.contains(p)) {
                    by_prefix.entry(prefix).or_default().push(f);
                    continue;
                }
            }
            next_remaining.push(f);
        }
        remaining = next_remaining;
        for (prefix, group) in by_prefix {
            let raw_name = prefix.rsplit('/').next().unwrap_or("module");
            let id = unique_slug(raw_name, &mut used_ids);
            let mut paths = vec![format!("{prefix}/**/*.cs")];
            if group
                .iter()
                .any(|f| f.path.to_ascii_lowercase().ends_with(".axaml"))
            {
                paths.push(format!("{prefix}/**/*.axaml"));
            }
            if group
                .iter()
                .any(|f| f.path.to_ascii_lowercase().ends_with(".sql"))
            {
                paths.push(format!("{prefix}/**/*.sql"));
            }
            // Stora C#/.csproj-moduler har många publika typer och saknar en enskild barrel-fasad som standard.
            let facade = None;
            let symbols = collect_top_symbols(&group, None);
            let is_entry = has_entry_token(&id);
            drafts.push(DraftBlock {
                id,
                paths,
                facade,
                symbols,
                file_count: group.len(),
                is_entry_hint: is_entry,
            });
        }
    }

    // Steg B2: Fristående SQL-mappar (t.ex. migreringar & scheman grupperade per mapp)
    let mut sql_by_dir: BTreeMap<String, Vec<&ObservedFile>> = BTreeMap::new();
    let mut non_sql_remaining = Vec::new();
    for f in remaining {
        if f.path.to_ascii_lowercase().ends_with(".sql") {
            sql_by_dir.entry(parent_dir(&f.path).to_string()).or_default().push(f);
        } else {
            non_sql_remaining.push(f);
        }
    }
    remaining = non_sql_remaining;
    for (dir, group) in sql_by_dir {
        let raw_name = dir.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("sql");
        let id = unique_slug(raw_name, &mut used_ids);
        let glob = if dir.is_empty() { "*.sql".to_string() } else { format!("{dir}/**/*.sql") };
        let symbols = collect_top_symbols(&group, None);
        drafts.push(DraftBlock {
            id,
            paths: vec![glob],
            facade: None,
            symbols,
            file_count: group.len(),
            is_entry_hint: false,
        });
    }

    // Steg C: Övriga filer (Python/TS/JS eller ensamma enkelprojekt)
    if !remaining.is_empty() {
        append_file_groups(&remaining, &mut used_ids, &mut drafts);
    }
    drafts
}

fn append_file_groups(
    files: &[&ObservedFile],
    used_ids: &mut BTreeSet<String>,
    out: &mut Vec<DraftBlock>,
) {
    let mut exact_stems: BTreeSet<(String, String)> = BTreeSet::new();
    for f in files {
        let dir = parent_dir(&f.path);
        let stem = file_stem(&f.path);
        if stem != "__init__" && stem != "mod" && stem != "lib" {
            exact_stems.insert((dir.to_string(), stem.to_string()));
        }
    }

    let mut grouped: BTreeMap<String, Vec<&ObservedFile>> = BTreeMap::new();
    for f in files {
        let dir = parent_dir(&f.path);
        let stem = file_stem(&f.path);
        let raw_key = if stem == "__init__" || stem == "mod" || stem == "lib" {
            dir.rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("root")
                .to_string()
        } else if let Some((prefix, _)) = stem.split_once('_') {
            if exact_stems.contains(&(dir.to_string(), prefix.to_string())) {
                prefix.to_string()
            } else {
                stem.to_string()
            }
        } else {
            stem.to_string()
        };
        grouped.entry(raw_key).or_default().push(f);
    }

    for (raw_key, group) in grouped {
        let id = unique_slug(&raw_key, used_ids);
        let mut paths: Vec<String> = group.iter().map(|f| f.path.clone()).collect();
        paths.sort();
        paths.dedup();
        let facade = if group.len() > 1 {
            pick_facade(&group)
        } else {
            None
        };
        let symbols = collect_top_symbols(&group, facade.as_deref());
        let is_entry = matches!(
            id.as_str(),
            "main"
                | "cli"
                | "app"
                | "ui"
                | "server"
                | "api"
                | "dashboard"
                | "briefing"
                | "web"
                | "gui"
                | "view"
                | "views"
                | "frontend"
        ) || id.starts_with("cli_")
            || id.ends_with("_cli")
            || id.ends_with("_ui");
        out.push(DraftBlock {
            id,
            paths,
            facade,
            symbols,
            file_count: group.len(),
            is_entry_hint: is_entry,
        });
    }
}

pub(super) fn build_doc_specs(candidates: &[super::analyzer_types::InitDocCandidate]) -> Vec<DocSpec> {
    let mut used = BTreeSet::new();
    candidates
        .iter()
        .map(|c| {
            let stem = file_stem(&c.path);
            let id = unique_slug(stem, &mut used);
            DocSpec {
                id,
                path: normalize_rel_path(&c.path),
                title: c.title.clone(),
                summary: c.summary.clone(),
                blocks: Vec::new(),
                tags: Vec::new(),
            }
        })
        .collect()
}

fn crate_src_prefix(path: &str) -> Option<String> {
    if path == "src" || path.starts_with("src/") {
        return Some("src".to_string());
    }
    path.find("/src/").map(|idx| path[..idx + 4].to_string())
}

fn cs_project_prefix(path: &str) -> Option<String> {
    let dir = parent_dir(path);
    if dir.is_empty() {
        return None;
    }
    if let Some((before, after)) = dir.split_once("/src/") {
        let proj = after.split('/').next().unwrap_or(after);
        if !proj.is_empty() {
            return Some(format!("{before}/src/{proj}"));
        }
    }
    if let Some(rest) = dir.strip_prefix("src/") {
        let proj = rest.split('/').next().unwrap_or(rest);
        if !proj.is_empty() {
            return Some(format!("src/{proj}"));
        }
    }
    for container in ["apps/", "tools/", "packages/", "libs/"] {
        if let Some(rest) = dir.strip_prefix(container) {
            let proj = rest.split('/').next().unwrap_or(rest);
            if !proj.is_empty() {
                return Some(format!("{container}{proj}"));
            }
        }
    }
    Some(dir.split('/').next().unwrap_or(dir).to_string())
}

fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

fn file_stem(path: &str) -> &str {
    let fname = path.rsplit('/').next().unwrap_or(path);
    fname.rsplit_once('.').map(|(s, _)| s).unwrap_or(fname)
}

fn pick_facade(group: &[&ObservedFile]) -> Option<String> {
    for candidate_name in [
        "lib.rs",
        "mod.rs",
        "__init__.py",
        "index.ts",
        "index.tsx",
        "index.js",
        "index.mjs",
        "Program.cs",
        "main.rs",
        "main.py",
    ] {
        if let Some(f) = group
            .iter()
            .find(|f| f.path.rsplit('/').next() == Some(candidate_name))
        {
            return Some(f.path.clone());
        }
    }
    group
        .iter()
        .min_by_key(|f| {
            let lower = f.path.to_ascii_lowercase();
            let fname = lower.rsplit('/').next().unwrap_or(&lower);
            let tier = if lower.ends_with(".axaml") {
                3u8
            } else if lower.ends_with(".axaml.cs") {
                1u8
            } else if lower.ends_with(".cs") && fname.matches('.').count() > 1 {
                2u8
            } else {
                0u8
            };
            (tier, f.path.len(), &f.path)
        })
        .map(|f| f.path.clone())
}

fn is_cs_or_axaml_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".cs") || lower.ends_with(".axaml")
}

fn collect_top_symbols(group: &[&ObservedFile], facade: Option<&str>) -> Vec<String> {
    let mut out = BTreeSet::new();
    for f in group {
        if facade.is_some_and(|fac| fac != f.path)
            && group.iter().any(|x| x.path == facade.unwrap_or(""))
        {
            continue;
        }
        for sym in &f.symbols {
            out.insert(sym.clone());
            if out.len() >= 5 {
                return out.into_iter().collect();
            }
        }
    }
    if out.is_empty() {
        for f in group {
            for sym in &f.symbols {
                out.insert(sym.clone());
                if out.len() >= 5 {
                    break;
                }
            }
        }
    }
    out.into_iter().collect()
}

fn unique_slug(raw: &str, used: &mut BTreeSet<String>) -> String {
    let mut base = String::new();
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            base.push(ch);
        } else if !base.ends_with('_') {
            base.push('_');
        }
    }
    let base = base.trim_matches('_').to_string();
    let base = if base.is_empty() {
        "module".to_string()
    } else {
        base
    };
    if used.insert(base.clone()) {
        return base;
    }
    let mut idx = 2usize;
    loop {
        let cand = format!("{base}_{idx}");
        if used.insert(cand.clone()) {
            return cand;
        }
        idx += 1;
    }
}
