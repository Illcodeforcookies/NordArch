use super::analyzer_init_blocks::{build_doc_specs, build_draft_blocks};
use super::analyzer_resolve::build_file_edges;
use super::analyzer_types::InitDiscovery;
use crate::schema::{
    normalize_rel_path, ArchSpec, BlockSpec, BlockStatus, MetaSpec, RulesSpec, UnmappedFileMode,
    ZoneSpec,
};
use std::collections::{BTreeMap, BTreeSet};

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
            exclude_paths: Vec::new(),
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: Vec::new(),
            rejected_paths: Vec::new(),
            allow_duplicate_symbols: Vec::new(),
            allow_duplicate_pairs: Vec::new(),
            allow_unused: Vec::new(),
            ignored_cycles: Vec::new(),
            sql_allowed_tags: Vec::new(),
            forbid_pure_implicit_state: false,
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
        canonical_blocks: Vec::new(),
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

    // Flytta kända gränssnittsklossar (cli, dashboard m.fl.) upp till interface när alla
    // deras inkommande anropare redan ligger i interface (garanterar 0 nya zonbrott).
    for _ in 0..drafts.len() {
        let mut changed = false;
        for d in &drafts {
            if !d.is_entry_hint || assigned_zone.get(&d.id).copied() != Some("core") {
                continue;
            }
            let callers_all_interface = in_deg.get(&d.id).is_some_and(|callers| {
                !callers.is_empty()
                    && callers
                        .iter()
                        .all(|c| assigned_zone.get(c).copied() == Some("interface"))
            });
            if callers_all_interface {
                assigned_zone.insert(d.id.clone(), "interface");
                changed = true;
            }
        }
        if !changed {
            break;
        }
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
            exclude_paths: Vec::new(),
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: Vec::new(),
            rejected_paths: Vec::new(),
            allow_duplicate_symbols: Vec::new(),
            allow_duplicate_pairs: Vec::new(),
            allow_unused: Vec::new(),
            ignored_cycles: Vec::new(),
            sql_allowed_tags: Vec::new(),
            forbid_pure_implicit_state: false,
        },
        zones,
        blocks,
        flows: Vec::new(),
        matrices: Vec::new(),
        docs,
        canonical_blocks: Vec::new(),
    }
    .normalized()
}
