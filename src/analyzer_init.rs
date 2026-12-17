use super::analyzer_resolve::build_file_edges;
use super::analyzer_types::InitDiscovery;
use crate::schema::{
    normalize_rel_path, ArchSpec, BlockSpec, BlockStatus, DocSpec, MetaSpec, ObservedFile,
    RulesSpec, UnmappedFileMode, ZoneSpec,
};
use std::collections::{BTreeMap, BTreeSet};

struct DraftBlock {
    id: String,
    paths: Vec<String>,
    facade: Option<String>,
    symbols: Vec<String>,
    file_count: usize,
    is_entry_hint: bool,
}

pub fn generate_initial_arch(discovery: &InitDiscovery, lang_sv: bool) -> ArchSpec {
    let mut files = discovery.files.clone();
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let drafts = build_draft_blocks(&files);
    let mut file_to_block: BTreeMap<String, String> = BTreeMap::new();
    let mut block_ids = Vec::with_capacity(drafts.len());

    let mut temp_blocks = Vec::with_capacity(drafts.len());
    for d in &drafts {
        block_ids.push(d.id.clone());
        temp_blocks.push(BlockSpec {
            id: d.id.clone(),
            zone: "core".to_string(),
            status: BlockStatus::Active,
            tags: Vec::new(),
            summary: format!("Module {}", d.id),
            paths: d.paths.clone(),
            facade: d.facade.clone(),
            symbols: Vec::new(),
        });
    }

    let temp_spec = ArchSpec {
        schema_version: 1,
        includes: Vec::new(),
        meta: MetaSpec {
            project: discovery.project.clone(),
            languages: discovery.languages.clone(),
            roots: discovery.roots.clone(),
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: Vec::new(),
            rejected_paths: Vec::new(),
            allow_duplicate_symbols: Vec::new(),
        },
        zones: vec![ZoneSpec {
            id: "core".to_string(),
            name: "Core".to_string(),
            layer: 0,
            allowed_deps: Vec::new(),
            display: None,
        }],
        blocks: temp_blocks,
        flows: Vec::new(),
        matrices: Vec::new(),
        docs: Vec::new(),
    };

    let matcher = super::BlockMatcher::new(&temp_spec)
        .unwrap_or_else(|_| unreachable!("draft paths are normalized concrete paths or valid globs"));

    for f in &mut files {
        let norm = normalize_rel_path(&f.path);
        let bid = matcher.match_path(&norm);
        if let Some(id) = &bid {
            file_to_block.insert(norm.clone(), id.clone());
        }
        f.path = norm;
        f.block_id = bid;
    }

    let file_edges = build_file_edges(&temp_spec, &files);
    let mut out_deg: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut in_deg: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in &file_edges {
        if let (Some(fb), Some(tb)) = (file_to_block.get(&e.from), file_to_block.get(&e.to)) {
            if fb != tb {
                out_deg.entry(fb.clone()).or_default().insert(tb.clone());
                in_deg.entry(tb.clone()).or_default().insert(fb.clone());
            }
        }
    }

    // Placera klossar skiktat så zonberoenden alltid går nedåt utan falska zonbrott:
    // - foundation: 0 utgående klossberoenden (kan därför aldrig bryta allowed_deps: [])
    // - interface: 0 inkommande klossberoenden (och utgående > 0 eller startpunktshints)
    // - core: övriga klossar (kan fritt anropa varandra + foundation)
    let mut assigned_zone: BTreeMap<String, &'static str> = BTreeMap::new();
    for d in &drafts {
        let outs = out_deg.get(&d.id).map_or(0, BTreeSet::len);
        let ins = in_deg.get(&d.id).map_or(0, BTreeSet::len);
        let z = if outs == 0 && (drafts.len() > 1 || !d.is_entry_hint) {
            "foundation"
        } else if ins == 0 && (outs > 0 || d.is_entry_hint) {
            "interface"
        } else {
            "core"
        };
        assigned_zone.insert(d.id.clone(), z);
    }

    let used_zones: BTreeSet<&str> = assigned_zone.values().copied().collect();
    let has_foundation = used_zones.contains("foundation");
    let has_core = used_zones.contains("core");
    let has_interface = used_zones.contains("interface");

    let mut zones = Vec::new();
    let mut layer = 0u32;
    if has_foundation {
        zones.push(ZoneSpec {
            id: "foundation".to_string(),
            name: if lang_sv { "Grundplatta" } else { "Foundation" }.to_string(),
            layer,
            allowed_deps: Vec::new(),
            display: Some("bus".to_string()),
        });
        layer += 1;
    }
    if has_core {
        let mut allowed = Vec::new();
        if has_foundation {
            allowed.push("foundation".to_string());
        }
        zones.push(ZoneSpec {
            id: "core".to_string(),
            name: if lang_sv { "Kärna" } else { "Core" }.to_string(),
            layer,
            allowed_deps: allowed,
            display: None,
        });
        layer += 1;
    }
    if has_interface || zones.is_empty() {
        let mut allowed = Vec::new();
        if has_foundation {
            allowed.push("foundation".to_string());
        }
        if has_core {
            allowed.push("core".to_string());
        }
        zones.push(ZoneSpec {
            id: "interface".to_string(),
            name: if lang_sv { "Gränssnitt" } else { "Interface" }.to_string(),
            layer,
            allowed_deps: allowed,
            display: None,
        });
    }

    let default_zone = zones.first().map(|z| z.id.as_str()).unwrap_or("interface");
    let blocks: Vec<BlockSpec> = drafts
        .into_iter()
        .map(|d| {
            let zone = assigned_zone
                .get(&d.id)
                .copied()
                .filter(|z| zones.iter().any(|zs| zs.id == *z))
                .unwrap_or(default_zone);
            let outs = out_deg.get(&d.id).map_or(0, BTreeSet::len);
            let ins = in_deg.get(&d.id).map_or(0, BTreeSet::len);
            let summary = if lang_sv {
                format!("Auto-kloss ({} filer, {} in, {} ut)", d.file_count, ins, outs)
            } else {
                format!("Auto block ({} files, {} in, {} out)", d.file_count, ins, outs)
            };
            BlockSpec {
                id: d.id,
                zone: zone.to_string(),
                status: BlockStatus::Active,
                tags: Vec::new(),
                summary,
                paths: d.paths,
                facade: d.facade,
                symbols: d.symbols,
            }
        })
        .collect();

    let docs = build_doc_specs(&discovery.docs);

    ArchSpec {
        schema_version: 1,
        includes: Vec::new(),
        meta: MetaSpec {
            project: discovery.project.clone(),
            languages: discovery.languages.clone(),
            roots: discovery.roots.clone(),
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: Vec::new(),
            rejected_paths: Vec::new(),
            allow_duplicate_symbols: Vec::new(),
        },
        zones,
        blocks,
        flows: Vec::new(),
        matrices: Vec::new(),
        docs,
    }
    .normalized()
}

fn build_draft_blocks(files: &[ObservedFile]) -> Vec<DraftBlock> {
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

    // 1. Upptäck multi-crate Rust-arbetsyta (t.ex. crates/engine_math/src/...)
    let mut crate_prefixes: BTreeSet<String> = BTreeSet::new();
    for f in files {
        if f.path.ends_with(".rs") {
            if let Some(prefix) = crate_src_prefix(&f.path) {
                crate_prefixes.insert(prefix);
            }
        }
    }
    if crate_prefixes.len() > 1 {
        let mut by_prefix: BTreeMap<String, Vec<&ObservedFile>> = BTreeMap::new();
        let mut leftovers: Vec<&ObservedFile> = Vec::new();
        for f in files {
            if let Some(prefix) = crate_src_prefix(&f.path).filter(|p| crate_prefixes.contains(p)) {
                by_prefix.entry(prefix).or_default().push(f);
            } else {
                leftovers.push(f);
            }
        }
        let mut drafts = Vec::new();
        let mut used_ids = BTreeSet::new();
        for (prefix, group) in by_prefix {
            let raw_name = prefix
                .trim_end_matches("/src")
                .rsplit('/')
                .next()
                .unwrap_or("crate");
            let id = unique_slug(raw_name, &mut used_ids);
            let paths = vec![format!("{prefix}/**/*.rs")];
            let facade = pick_facade(&group);
            let symbols = collect_top_symbols(&group, facade.as_deref());
            let is_entry = id.contains("app") || id.contains("cli") || id.contains("main") || id.contains("bin");
            drafts.push(DraftBlock {
                id,
                paths,
                facade,
                symbols,
                file_count: group.len(),
                is_entry_hint: is_entry,
            });
        }
        if !leftovers.is_empty() {
            append_file_groups(&leftovers, &mut used_ids, &mut drafts);
        }
        return drafts;
    }

    // 2. Upptäck flermapps-C#-projekt (t.ex. src/MyApp.Core/*.cs, src/MyApp.Infra/*.cs + *.axaml)
    let mut cs_dirs: BTreeSet<String> = BTreeSet::new();
    for f in files {
        if is_cs_or_axaml_path(&f.path) {
            if let Some(prefix) = cs_project_prefix(&f.path) {
                cs_dirs.insert(prefix);
            }
        }
    }
    if cs_dirs.len() > 1 {
        let mut by_prefix: BTreeMap<String, Vec<&ObservedFile>> = BTreeMap::new();
        let mut leftovers: Vec<&ObservedFile> = Vec::new();
        for f in files {
            if is_cs_or_axaml_path(&f.path) {
                if let Some(prefix) = cs_project_prefix(&f.path).filter(|p| cs_dirs.contains(p)) {
                    by_prefix.entry(prefix).or_default().push(f);
                    continue;
                }
            }
            leftovers.push(f);
        }
        let mut drafts = Vec::new();
        let mut used_ids = BTreeSet::new();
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
            let facade = pick_facade(&group);
            let symbols = collect_top_symbols(&group, facade.as_deref());
            let is_entry =
                id.contains("app") || id.contains("cli") || id.contains("main") || id.contains("api");
            drafts.push(DraftBlock {
                id,
                paths,
                facade,
                symbols,
                file_count: group.len(),
                is_entry_hint: is_entry,
            });
        }
        if !leftovers.is_empty() {
            append_file_groups(&leftovers, &mut used_ids, &mut drafts);
        }
        return drafts;
    }

    // 3. Standardgruppering per modul/filstam (slår ihop foo_*.ext under foo när foo.ext finns)
    let file_refs: Vec<&ObservedFile> = files.iter().collect();
    let mut drafts = Vec::new();
    let mut used_ids = BTreeSet::new();
    append_file_groups(&file_refs, &mut used_ids, &mut drafts);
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
            dir.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("root").to_string()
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
        let is_entry = matches!(id.as_str(), "main" | "cli" | "app" | "ui" | "server" | "api");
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

fn build_doc_specs(candidates: &[super::analyzer_types::InitDocCandidate]) -> Vec<DocSpec> {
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
    if let Some(rest) = dir.strip_prefix("src/") {
        let proj = rest.split('/').next().unwrap_or(rest);
        if !proj.is_empty() {
            return Some(format!("src/{proj}"));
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
    let shortest = group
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
        .map(|f| f.path.clone());
    shortest
}

fn is_cs_or_axaml_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".cs") || lower.ends_with(".axaml")
}

fn collect_top_symbols(group: &[&ObservedFile], facade: Option<&str>) -> Vec<String> {
    let mut out = BTreeSet::new();
    for f in group {
        if facade.is_some_and(|fac| fac != f.path) && group.iter().any(|x| x.path == facade.unwrap_or("")) {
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
