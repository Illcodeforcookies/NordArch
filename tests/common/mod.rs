#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    pub fn new(prefix: &str) -> Self {
        let id = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::var_os("NORDARCH_TEST_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("nordarch_test_tmp"));
        let base = root.join(format!("{}_{}_{}", prefix, std::process::id(), id));
        std::fs::create_dir_all(&base).expect("kunde inte skapa test_tmp");
        Self { path: base }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn write_utf8(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content.as_bytes()).unwrap();
}

pub fn snapshot_tree(root: &Path) -> BTreeMap<String, Option<(u64, u128)>> {
    let mut map = BTreeMap::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.unwrap();
        let p = entry.path();
        if p == root {
            continue;
        }
        let rel = p
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let meta = entry.metadata().unwrap();
        if meta.is_dir() {
            // Windows NTFS uppdaterar mappars mtime fördröjt efter skapade barnfiler; kontrollera mappens existens + alla filers exakta storlek/mtime.
            map.insert(rel, None);
        } else {
            let mtime = meta
                .modified()
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            map.insert(rel, Some((meta.len(), mtime)));
        }
    }
    map
}
