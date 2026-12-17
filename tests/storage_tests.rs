use nordarch::schema::{
    ArchSpec, LayoutSpec, ObservedFile, ObservedSnapshot, ZonePos,
};
use nordarch::storage::{
    collect_project_files, load_arch_spec, load_layout_spec, write_layout_atomic,
    write_observed_cache_atomic,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test_tmp")
            .join(format!("{}_{}_{}", prefix, std::process::id(), id));
        std::fs::create_dir_all(&base).expect("kunde inte skapa test_tmp");
        Self { path: base }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn write_file_utf8(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content.as_bytes()).unwrap();
}

fn snapshot_tree(root: &Path) -> BTreeMap<String, Option<(u64, u128)>> {
    let mut map = BTreeMap::new();
    fn visit(base: &Path, dir: &Path, out: &mut BTreeMap<String, Option<(u64, u128)>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let p = entry.path();
            let rel = p
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let meta = entry.metadata().unwrap();
            if meta.is_dir() {
                // Windows NTFS uppdaterar mappars mtime fördröjt efter skapade barnfiler; kontrollera mappens existens + alla filers exakta storlek/mtime.
                out.insert(rel, None);
                visit(base, &p, out);
            } else {
                let mtime = meta
                    .modified()
                    .unwrap()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos();
                out.insert(rel, Some((meta.len(), mtime)));
            }
        }
    }
    visit(root, root, &mut map);
    map
}

fn sample_spec() -> ArchSpec {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "TestRepo", "languages": ["rust", "python"], "roots": ["src", "ui", "saknas_valfri"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": []
      },
      "zones": [
        { "id": "foundation", "name": "Grundplatta", "layer": 0, "allowed_deps": [] },
        { "id": "interface",  "name": "Gränssnitt",  "layer": 1, "allowed_deps": ["foundation"] }
      ],
      "blocks": [
        { "id": "schema", "zone": "foundation", "status": "active", "tags": ["pure"],
          "summary": "Schema", "paths": ["src/schema*.rs"] },
        { "id": "ui", "zone": "interface", "status": "active", "tags": ["ui"],
          "summary": "UI", "paths": ["ui/**"] }
      ]
    }"#;
    ArchSpec::from_json_str(raw).unwrap()
}

#[test]
fn load_arch_spec_handles_valid_bom_missing_and_invalid() {
    let dir = TempDirGuard::new("load_arch");
    let valid = dir.path().join("arch.json");
    let repo_arch = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join("arch.json");
    let content = std::fs::read_to_string(&repo_arch).unwrap();

    write_file_utf8(&valid, &content);
    let spec = load_arch_spec(&valid).expect("giltig arch.json ska laddas");
    assert_eq!(spec.meta.project, "NordArch");

    // Med UTF-8 BOM
    let bom_file = dir.path().join("arch_bom.json");
    let mut bom_bytes = vec![0xEF, 0xBB, 0xBF];
    bom_bytes.extend_from_slice(content.as_bytes());
    std::fs::write(&bom_file, &bom_bytes).unwrap();
    let spec_bom = load_arch_spec(&bom_file).expect("arch.json med UTF-8 BOM ska laddas");
    assert_eq!(spec_bom.meta.project, "NordArch");

    // Saknad fil och trasig JSON
    assert!(load_arch_spec(&dir.path().join("finns_ej.json")).is_err());
    let broken = dir.path().join("broken.json");
    write_file_utf8(&broken, "{ ej giltig json");
    assert!(load_arch_spec(&broken).is_err());
}

#[test]
fn collect_project_files_is_read_only_deterministic_and_respects_globs() {
    let dir = TempDirGuard::new("collect");
    let root = dir.path();

    write_file_utf8(&root.join("src/schema.rs"), "pub struct A;\npub struct B;\n");
    write_file_utf8(&root.join("src/sub/schema_extra.rs"), "// ska ej matcha src/schema*.rs\n");
    write_file_utf8(&root.join("src/åäö.rs"), "// räksmörgås\n// rad 2\r\n// rad 3");
    write_file_utf8(&root.join("src/empty.rs"), "");
    write_file_utf8(&root.join("ui/js/app.js"), "console.log('hej');\n");

    // Ignorerade mappar som aldrig får läsas in
    write_file_utf8(&root.join(".git/config"), "[core]\n");
    write_file_utf8(&root.join("target/debug/main.rs"), "fn fake() {}\n");
    write_file_utf8(&root.join(".nordarch/observed.json"), "{}\n");
    write_file_utf8(&root.join("src/__pycache__/mod.py"), "x = 1\n");
    write_file_utf8(&root.join("ui/node_modules/pkg/index.js"), "module.exports = 1;\n");

    let before = snapshot_tree(root);
    let spec = sample_spec();
    let files = collect_project_files(root, &spec).expect("insamling ska lyckas");
    let after = snapshot_tree(root);

    assert_eq!(before, after, "collect_project_files får aldrig skriva eller ändra målmappen");

    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        vec![
            "src/empty.rs",
            "src/schema.rs",
            "src/sub/schema_extra.rs",
            "src/åäö.rs",
            "ui/js/app.js"
        ]
    );

    let schema_file = files.iter().find(|f| f.path == "src/schema.rs").unwrap();
    assert_eq!(schema_file.lines, 2);
    assert_eq!(schema_file.block_id.as_deref(), Some("schema"));

    // Globset med literal_separator(true): src/schema*.rs får INTE matcha src/sub/schema_extra.rs
    let sub_file = files.iter().find(|f| f.path == "src/sub/schema_extra.rs").unwrap();
    assert_eq!(sub_file.block_id, None);

    let swedish = files.iter().find(|f| f.path == "src/åäö.rs").unwrap();
    assert_eq!(swedish.lines, 3);

    let empty = files.iter().find(|f| f.path == "src/empty.rs").unwrap();
    assert_eq!(empty.lines, 0);

    let ui_file = files.iter().find(|f| f.path == "ui/js/app.js").unwrap();
    assert_eq!(ui_file.block_id.as_deref(), Some("ui"));

    // Saknad projektrot måste ge Err
    assert!(collect_project_files(&root.join("finns_ej"), &spec).is_err());
}

#[test]
fn atomic_layout_and_observed_writes_leave_no_tmp_files() {
    let dir = TempDirGuard::new("atomic");
    let layout_path = dir.path().join("docs").join("arch.layout.json");
    assert!(load_layout_spec(&layout_path).unwrap().is_none());

    let mut zones_v1 = BTreeMap::new();
    zones_v1.insert("foundation".to_string(), ZonePos { x: 10.0, y: 20.0 });
    let layout_v1 = LayoutSpec {
        schema_version: 1,
        theme: Some("default".into()),
        collapsed_zones: vec!["foundation".into()],
        zones: zones_v1,
    };
    write_layout_atomic(&layout_path, &layout_v1).unwrap();
    let loaded_v1 = load_layout_spec(&layout_path).unwrap().unwrap();
    assert_eq!(loaded_v1, layout_v1);

    // Skriv över atomiskt
    let mut zones_v2 = BTreeMap::new();
    zones_v2.insert("interface".to_string(), ZonePos { x: 120.0, y: 40.0 });
    let layout_v2 = LayoutSpec {
        schema_version: 1,
        theme: None,
        collapsed_zones: vec![],
        zones: zones_v2,
    };
    write_layout_atomic(&layout_path, &layout_v2).unwrap();
    let loaded_v2 = load_layout_spec(&layout_path).unwrap().unwrap();
    assert_eq!(loaded_v2, layout_v2);

    // Skriv observed.json atomiskt
    let obs_path = dir.path().join(".nordarch").join("observed.json");
    let snap = ObservedSnapshot {
        schema_version: 1,
        scanner_version: nordarch::schema::OBSERVED_SCANNER_VERSION,
        project: "NordArch".into(),
        files: vec![ObservedFile {
            path: "src/schema.rs".into(),
            lines: 120,
            block_id: Some("schema".into()),
            symbols: vec!["ArchSpec".into()],
            ..ObservedFile::default()
        }],
    };
    write_observed_cache_atomic(&obs_path, &snap).unwrap();
    assert!(obs_path.is_file());

    // Kontrollera att inga .tmp-filer lämnats kvar
    let tree = snapshot_tree(dir.path());
    let leftovers: Vec<&String> = tree.keys().filter(|k| k.ends_with(".tmp")).collect();
    assert!(leftovers.is_empty(), "Inga .tmp-filer får lämnas kvar: {:?}", leftovers);
}
