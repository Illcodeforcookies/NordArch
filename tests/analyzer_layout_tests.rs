use nordarch::analyzer::{compute_ui_model, evaluate_architecture, UiRect};
use nordarch::schema::{
    ArchSpec, BlockSpec, BlockStatus, ForbidTagRule, LayoutSpec, MetaSpec, ModuleDecl,
    ObservedFile, RulesSpec, UnmappedFileMode, ZonePos, ZoneSpec,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

fn sample_spec() -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        includes: vec![],
        meta: MetaSpec {
            project: "LayoutTest".to_string(),
            languages: vec!["rust".to_string()],
            roots: vec!["src".to_string()],
            exclude_paths: vec![],
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: vec![ForbidTagRule {
                from_tag: "pure".to_string(),
                to_tags: vec!["io".to_string()],
                reason: "Ren logik får ej röra I/O".to_string(),
            }],
            rejected_paths: vec![],
            allow_duplicate_symbols: vec![],
            allow_duplicate_pairs: vec![],
            allow_unused: vec![],
            ignored_cycles: vec![],
            sql_allowed_tags: vec![],
            forbid_pure_implicit_state: false,
        },
        zones: vec![
            ZoneSpec {
                id: "foundation".to_string(),
                name: "Grundplatta".to_string(),
                layer: 0,
                allowed_deps: vec![],
                display: Some("bus".to_string()),
            },
            ZoneSpec {
                id: "analysis".to_string(),
                name: "Analys".to_string(),
                layer: 1,
                allowed_deps: vec!["foundation".to_string()],
                display: None,
            },
            ZoneSpec {
                id: "adapters".to_string(),
                name: "Adapters".to_string(),
                layer: 1,
                allowed_deps: vec!["foundation".to_string(), "analysis".to_string()],
                display: None,
            },
            ZoneSpec {
                id: "interface".to_string(),
                name: "Gränssnitt".to_string(),
                layer: 2,
                allowed_deps: vec![
                    "foundation".to_string(),
                    "analysis".to_string(),
                    "adapters".to_string(),
                ],
                display: None,
            },
        ],
        blocks: vec![
            BlockSpec {
                id: "schema".to_string(),
                zone: "foundation".to_string(),
                status: BlockStatus::Active,
                tags: vec!["pure".to_string(), "hub".to_string()],
                summary: "Grundmodell".to_string(),
                paths: vec!["src/schema.rs".to_string()],
                facade: Some("src/schema.rs".to_string()),
                symbols: vec!["ArchSpec".to_string()],
            },
            BlockSpec {
                id: "analyzer".to_string(),
                zone: "analysis".to_string(),
                status: BlockStatus::Active,
                tags: vec!["pure".to_string()],
                summary: "Regelmotor".to_string(),
                paths: vec!["src/analyzer.rs".to_string()],
                facade: Some("src/analyzer.rs".to_string()),
                symbols: vec![],
            },
            BlockSpec {
                id: "storage".to_string(),
                zone: "adapters".to_string(),
                status: BlockStatus::Active,
                tags: vec!["io".to_string()],
                summary: "Lagring".to_string(),
                paths: vec!["src/storage.rs".to_string()],
                facade: Some("src/storage.rs".to_string()),
                symbols: vec![],
            },
            BlockSpec {
                id: "main".to_string(),
                zone: "interface".to_string(),
                status: BlockStatus::Active,
                tags: vec!["io".to_string()],
                summary: "CLI".to_string(),
                paths: vec!["src/lib.rs".to_string(), "src/main.rs".to_string()],
                facade: None,
                symbols: vec![],
            },
        ],
        flows: vec![],
        matrices: vec![],
        docs: vec![],
        canonical_blocks: vec![],
    }
}

fn rs_file(path: &str, lines: usize, imports: &[&str], symbols: &[&str]) -> ObservedFile {
    ObservedFile {
        path: path.to_string(),
        lines,
        language: Some("rust".to_string()),
        imports: imports.iter().map(|s| (*s).to_string()).collect(),
        symbols: symbols.iter().map(|s| (*s).to_string()).collect(),
        ..ObservedFile::default()
    }
}

fn rects_overlap(a: &UiRect, b: &UiRect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

#[test]
fn ui_model_is_deterministic_ordered_by_layer_and_marks_violations() {
    let spec = sample_spec();
    // analyzer -> storage bryter både zone_dep och forbid_tag_dep (pure -> io)
    // main -> schema + main -> analyzer + analyzer -> schema ger redundant kant main -> schema
    let lib_file = ObservedFile {
        path: "src/lib.rs".to_string(),
        lines: 10,
        language: Some("rust".to_string()),
        modules: vec![
            ModuleDecl {
                name: "schema".to_string(),
                is_pub: true,
                path_attr: None,
            },
            ModuleDecl {
                name: "analyzer".to_string(),
                is_pub: true,
                path_attr: None,
            },
            ModuleDecl {
                name: "storage".to_string(),
                is_pub: true,
                path_attr: None,
            },
        ],
        ..ObservedFile::default()
    };
    let files = vec![
        lib_file,
        rs_file("src/schema.rs", 120, &[], &["ArchSpec"]),
        rs_file(
            "src/analyzer.rs",
            220,
            &["crate::schema", "crate::storage"],
            &[],
        ),
        rs_file("src/storage.rs", 180, &["crate::schema"], &[]),
        rs_file(
            "src/main.rs",
            560,
            &["layouttest::schema", "layouttest::analyzer", "layouttest::storage"],
            &[],
        ),
        rs_file("src/orphan.rs", 42, &[], &[]),
    ];

    let analysis = evaluate_architecture(&spec, &files, false).expect("evaluate");
    let m1 = compute_ui_model(&analysis, None);
    let m2 = compute_ui_model(&analysis, None);

    assert_eq!(
        serde_json::to_string(&m1).unwrap(),
        serde_json::to_string(&m2).unwrap(),
        "compute_ui_model måste vara 100 % deterministisk"
    );
    assert_eq!(m1.default_zoom, "city");
    assert_eq!(m1.unmapped_files.len(), 1);
    assert_eq!(m1.unmapped_files[0].path, "src/orphan.rs");
    assert!(m1.redundant_edge_count >= 1);

    let iface = m1.zones.iter().find(|z| z.id == "interface").unwrap();
    let mid = m1.zones.iter().find(|z| z.id == "analysis").unwrap();
    let bus = m1.zones.iter().find(|z| z.id == "foundation").unwrap();
    assert!(iface.rect.y < mid.rect.y, "Högsta lagret ska ligga överst");
    assert!(mid.rect.y < bus.rect.y, "Grundplattan (bus) ska ligga nederst");

    // Inga zoner får överlappa
    for i in 0..m1.zones.len() {
        for j in (i + 1)..m1.zones.len() {
            assert!(
                !rects_overlap(&m1.zones[i].rect, &m1.zones[j].rect),
                "Zoner {} och {} överlappar",
                m1.zones[i].id,
                m1.zones[j].id
            );
        }
    }

    let schema_blk = m1.blocks.iter().find(|b| b.id == "schema").unwrap();
    assert!(schema_blk.is_bus);
    let port = schema_blk.port_code.as_ref().expect("bus-kloss måste ha port_code");
    let main_blk = m1.blocks.iter().find(|b| b.id == "main").unwrap();
    assert!(main_blk.bus_ports.contains(port));
    assert_eq!(main_blk.health, "yellow", "560/600 rader ska ge gul varning");

    let bad_edge = m1
        .block_edges
        .iter()
        .find(|e| e.from == "analyzer" && e.to == "storage")
        .expect("kant analyzer -> storage ska finnas");
    assert!(bad_edge.has_violation, "förbjuden kant måste markeras has_violation");
}

#[test]
fn ui_model_applies_finite_saved_layout_and_ignores_non_finite() {
    let spec = sample_spec();
    let files = vec![
        rs_file("src/schema.rs", 50, &[], &["ArchSpec"]),
        rs_file("src/analyzer.rs", 50, &["crate::schema"], &[]),
        rs_file("src/storage.rs", 50, &["crate::schema"], &[]),
        rs_file("src/main.rs", 50, &["crate::analyzer"], &[]),
    ];
    let analysis = evaluate_architecture(&spec, &files, false).expect("evaluate");

    let mut zones = BTreeMap::new();
    zones.insert("interface".to_string(), ZonePos { x: 420.0, y: 80.0 });
    zones.insert(
        "analysis".to_string(),
        ZonePos {
            x: f64::NAN,
            y: 200.0,
        },
    );
    let saved = LayoutSpec {
        schema_version: 1,
        theme: None,
        lang: None,
        collapsed_zones: vec![],
        zones,
    };

    let model = compute_ui_model(&analysis, Some(&saved));
    let iface = model.zones.iter().find(|z| z.id == "interface").unwrap();
    assert!((iface.rect.x - 420.0).abs() < 1e-6);
    assert!((iface.rect.y - 80.0).abs() < 1e-6);

    let main_blk = model.blocks.iter().find(|b| b.id == "main").unwrap();
    assert!((main_blk.rect.x - (iface.rect.x + main_blk.rel_x)).abs() < 1e-6);
    assert!((main_blk.rect.y - (iface.rect.y + main_blk.rel_y)).abs() < 1e-6);

    let analysis_zone = model.zones.iter().find(|z| z.id == "analysis").unwrap();
    assert!(analysis_zone.rect.x.is_finite() && analysis_zone.rect.y.is_finite());
}

#[test]
fn ui_model_500_nodes_has_zero_overlaps_and_fast_layout() {
    let mut zones = Vec::new();
    let mut prev_zones: Vec<String> = Vec::new();
    for z in 0..8usize {
        let id = format!("z{z}");
        zones.push(ZoneSpec {
            id: id.clone(),
            name: format!("Zon {z}"),
            layer: if z == 0 { 0 } else { ((z - 1) / 3 + 1) as u32 },
            allowed_deps: prev_zones.clone(),
            display: if z == 0 { Some("bus".to_string()) } else { None },
        });
        prev_zones.push(id);
    }

    let mut blocks = Vec::new();
    let mut files = Vec::new();
    for i in 0..500usize {
        let z_idx = i % 8;
        let bid = format!("b_{i:03}");
        let path = format!("src/b_{i:03}.rs");
        blocks.push(BlockSpec {
            id: bid,
            zone: format!("z{z_idx}"),
            status: BlockStatus::Active,
            tags: if z_idx == 0 {
                vec!["pure".to_string(), "hub".to_string()]
            } else {
                vec!["pure".to_string()]
            },
            summary: format!("Kloss {i}"),
            paths: vec![path.clone()],
            facade: None,
            symbols: vec![],
        });
        let mut imports = Vec::new();
        if i >= 8 {
            imports.push(format!("crate::b_{:03}", i % 8));
        }
        files.push(ObservedFile {
            path,
            lines: 80,
            language: Some("rust".to_string()),
            imports,
            ..ObservedFile::default()
        });
    }

    let spec = ArchSpec {
        schema_version: 1,
        includes: vec![],
        meta: MetaSpec {
            project: "Stress500".to_string(),
            languages: vec!["rust".to_string()],
            roots: vec!["src".to_string()],
            exclude_paths: vec![],
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: vec![],
            rejected_paths: vec![],
            allow_duplicate_symbols: vec![],
            allow_duplicate_pairs: vec![],
            allow_unused: vec![],
            ignored_cycles: vec![],
            sql_allowed_tags: vec![],
            forbid_pure_implicit_state: false,
        },
        zones,
        blocks,
        flows: vec![],
        matrices: vec![],
        docs: vec![],
        canonical_blocks: vec![],
    };

    let analysis = evaluate_architecture(&spec, &files, false).expect("evaluate 500");
    let t0 = Instant::now();
    let model = compute_ui_model(&analysis, None);
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

    assert_eq!(model.blocks.len(), 500);
    assert_eq!(model.default_zoom, "system");
    assert!(
        elapsed_ms < 150.0,
        "Layoutberäkning för 500 noder tog {elapsed_ms:.1} ms (gräns < 150 ms)"
    );

    // 0 överlappande zoner
    for i in 0..model.zones.len() {
        for j in (i + 1)..model.zones.len() {
            assert!(
                !rects_overlap(&model.zones[i].rect, &model.zones[j].rect),
                "Zoner {} och {} överlappar",
                model.zones[i].id,
                model.zones[j].id
            );
        }
    }

    // 0 överlappande klossar och unika portkoder
    for i in 0..model.blocks.len() {
        for j in (i + 1)..model.blocks.len() {
            assert!(
                !rects_overlap(&model.blocks[i].rect, &model.blocks[j].rect),
                "Klossar {} och {} överlappar",
                model.blocks[i].id,
                model.blocks[j].id
            );
        }
    }
    let port_codes: Vec<&str> = model
        .blocks
        .iter()
        .filter_map(|b| b.port_code.as_deref())
        .collect();
    let unique_ports: BTreeSet<&str> = port_codes.iter().copied().collect();
    assert_eq!(port_codes.len(), unique_ports.len(), "Portkoder måste vara unika");
}
