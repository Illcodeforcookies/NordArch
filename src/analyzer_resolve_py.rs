use crate::schema::{normalize_rel_path, ArchSpec, ObservedFile};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct PyIndex {
    py_files: BTreeSet<String>,
    mod_to_file: BTreeMap<String, String>,
}

impl PyIndex {
    pub(super) fn build(spec: &ArchSpec, files: &[ObservedFile]) -> Self {
        let mut py_files = BTreeSet::new();
        for f in files {
            if is_python_file(f) {
                py_files.insert(f.path.clone());
            }
        }

        let mut base_roots: BTreeSet<String> = BTreeSet::new();
        for root in &spec.meta.roots {
            let norm = normalize_rel_path(root);
            if norm == "." {
                base_roots.insert(".".to_string());
                continue;
            }
            let init_in_root = format!("{norm}/__init__.py");
            let is_package_dir = py_files.contains(&init_in_root);
            if is_package_dir {
                // Paketmapp (t.ex. `src/northimprove`): använd bara föräldermappen så `trace.py` aldrig skuggar Python stdlib `trace`.
                if let Some(parent) = parent_dir(&norm) {
                    base_roots.insert(parent);
                } else {
                    base_roots.insert(".".to_string());
                }
            } else if let Some(parent) = parent_dir(&norm) {
                // Namespace-paket under t.ex. `src/mini`: använd föräldermappen (`src`), inte `src/mini` självt.
                base_roots.insert(parent);
            } else {
                // Ren källrot på toppnivå (t.ex. `src` eller `app`).
                base_roots.insert(norm);
            }
        }
        if py_files.iter().any(|p| p.starts_with("src/")) {
            base_roots.insert("src".to_string());
        }
        base_roots.insert(".".to_string());

        let mut ordered_roots: Vec<String> = base_roots.into_iter().collect();
        ordered_roots.sort_by(|a, b| {
            let a_is_dot = a == ".";
            let b_is_dot = b == ".";
            a_is_dot
                .cmp(&b_is_dot)
                .then_with(|| b.len().cmp(&a.len()))
                .then_with(|| a.cmp(b))
        });

        let mut mod_to_file = BTreeMap::new();
        for path in &py_files {
            for base in &ordered_roots {
                let rel = if base == "." {
                    Some(path.as_str())
                } else {
                    path.strip_prefix(&format!("{base}/"))
                };
                let Some(rel_path) = rel else {
                    continue;
                };
                let Some(no_ext) = rel_path.strip_suffix(".py") else {
                    continue;
                };
                let mut segs: Vec<&str> = no_ext.split('/').filter(|s| !s.is_empty()).collect();
                if segs.last() == Some(&"__init__") {
                    segs.pop();
                }
                if !segs.is_empty() {
                    let dotted = segs.join(".");
                    mod_to_file.entry(dotted).or_insert_with(|| path.clone());
                }
            }
        }

        Self {
            py_files,
            mod_to_file,
        }
    }

    pub(super) fn resolve_import(
        &self,
        from_file: &str,
        raw: &str,
    ) -> Option<(String, Option<String>)> {
        let (mod_part, sym_opt) = match raw.split_once("::") {
            Some((m, s)) => (m, Some(s.to_string())),
            None => (raw, None),
        };

        if mod_part.starts_with('.') {
            return self.resolve_relative(from_file, mod_part, sym_opt);
        }

        if let Some(sym) = &sym_opt {
            if sym != "*" {
                let combined = format!("{mod_part}.{sym}");
                if let Some(found) = self.mod_to_file.get(&combined) {
                    return Some((found.clone(), None));
                }
            }
        }

        if let Some(found) = self.mod_to_file.get(mod_part) {
            return Some((found.clone(), sym_opt));
        }

        if sym_opt.is_none() {
            let mut prefix = mod_part;
            while let Some((head, _)) = prefix.rsplit_once('.') {
                if let Some(found) = self.mod_to_file.get(head) {
                    return Some((found.clone(), None));
                }
                prefix = head;
            }
        }
        None
    }

    fn resolve_relative(
        &self,
        from_file: &str,
        mod_part: &str,
        sym_opt: Option<String>,
    ) -> Option<(String, Option<String>)> {
        let level = mod_part.bytes().take_while(|&b| b == b'.').count();
        if level == 0 {
            return None;
        }
        let rest = &mod_part[level..];
        let parent_owned = parent_dir(from_file);
        let mut dir_parts: Vec<&str> = match parent_owned.as_deref() {
            Some(p) => p.split('/').filter(|s| !s.is_empty()).collect(),
            None => Vec::new(),
        };
        let go_up = level - 1;
        if go_up > dir_parts.len() {
            return None;
        }
        dir_parts.truncate(dir_parts.len() - go_up);

        let mut base_segs: Vec<String> = dir_parts.into_iter().map(str::to_string).collect();
        if !rest.is_empty() {
            for seg in rest.split('.').filter(|s| !s.is_empty()) {
                base_segs.push(seg.to_string());
            }
        }

        if let Some(sym) = &sym_opt {
            if sym != "*" {
                let mut with_sym = base_segs.clone();
                with_sym.push(sym.clone());
                if let Some(found) = self.lookup_py_by_segs(&with_sym) {
                    return Some((found, None));
                }
            }
        }

        self.lookup_py_by_segs(&base_segs).map(|p| (p, sym_opt))
    }

    fn lookup_py_by_segs(&self, segs: &[String]) -> Option<String> {
        let joined = segs.join("/");
        let as_file = if joined.is_empty() {
            "__init__.py".to_string()
        } else {
            format!("{joined}.py")
        };
        if self.py_files.contains(&as_file) {
            return Some(as_file);
        }
        let as_pkg = if joined.is_empty() {
            "__init__.py".to_string()
        } else {
            format!("{joined}/__init__.py")
        };
        if self.py_files.contains(&as_pkg) {
            return Some(as_pkg);
        }
        None
    }
}

fn is_python_file(file: &ObservedFile) -> bool {
    file.language.as_deref() == Some("python")
        || (file.language.is_none() && file.path.ends_with(".py"))
}

fn parent_dir(path: &str) -> Option<String> {
    let (dir, _) = path.rsplit_once('/')?;
    if dir.is_empty() {
        None
    } else {
        Some(dir.to_string())
    }
}
