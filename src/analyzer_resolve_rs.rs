use crate::schema::{normalize_rel_path, ArchSpec, ObservedFile};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct RsIndex {
    file_to_loc: BTreeMap<String, (usize, Vec<String>)>,
    crate_mods: BTreeMap<(usize, Vec<String>), String>,
    crate_name_to_id: BTreeMap<String, usize>,
    mod_parent: BTreeMap<String, String>,
}

impl RsIndex {
    pub(super) fn build(spec: &ArchSpec, files: &[ObservedFile]) -> Self {
        let rs_map: BTreeMap<String, &ObservedFile> = files
            .iter()
            .filter(|f| is_rust_file(f))
            .map(|f| (f.path.clone(), f))
            .collect();

        let mut file_to_loc = BTreeMap::new();
        let mut crate_mods = BTreeMap::new();
        let mut crate_name_to_id = BTreeMap::new();
        let mut mod_parent = BTreeMap::new();
        let mut next_crate_id = 0usize;

        let mut roots: Vec<(String, bool)> = Vec::new();
        for path in rs_map.keys() {
            if path == "src/lib.rs" || path.ends_with("/src/lib.rs") || path == "lib.rs" {
                roots.push((path.clone(), true));
            } else if path == "src/main.rs" || path.ends_with("/src/main.rs") || path == "main.rs" {
                roots.push((path.clone(), false));
            }
        }
        // Bearbeta alltid `lib.rs` före `main.rs` så delade moduler behåller bibliotekscratens ägarskap.
        roots.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut lib_dir_to_crate: BTreeMap<String, usize> = BTreeMap::new();

        for (root_path, is_lib) in roots {
            let crate_id = next_crate_id;
            next_crate_id += 1;

            if is_lib {
                let crate_name = infer_rust_crate_name(&root_path, &spec.meta.project);
                crate_name_to_id.entry(crate_name).or_insert(crate_id);
                if let Some(dir) = parent_dir(&root_path) {
                    lib_dir_to_crate.insert(dir, crate_id);
                }
            }

            let mut visited = BTreeSet::new();
            walk_rust_mod_tree(
                crate_id,
                &root_path,
                Vec::new(),
                &rs_map,
                &mut file_to_loc,
                &mut crate_mods,
                &mut mod_parent,
                &mut visited,
            );
        }

        // Fallback för syntetiska tester eller fristående .rs-filer utan `lib.rs`/`main.rs`.
        let mut fallback_dir_crates: BTreeMap<String, usize> = BTreeMap::new();
        for path in rs_map.keys() {
            if file_to_loc.contains_key(path) {
                continue;
            }
            let src_dir = find_src_prefix(path).unwrap_or_else(|| ".".to_string());
            let crate_id = if let Some(&cid) = lib_dir_to_crate.get(&src_dir) {
                cid
            } else if let Some(&cid) = fallback_dir_crates.get(&src_dir) {
                cid
            } else {
                let cid = next_crate_id;
                next_crate_id += 1;
                fallback_dir_crates.insert(src_dir.clone(), cid);
                cid
            };
            let mod_path = fallback_mod_path(path, &src_dir);
            file_to_loc.insert(path.clone(), (crate_id, mod_path.clone()));
            crate_mods
                .entry((crate_id, mod_path))
                .or_insert_with(|| path.clone());
        }

        Self {
            file_to_loc,
            crate_mods,
            crate_name_to_id,
            mod_parent,
        }
    }

    pub(super) fn same_crate(&self, file_a: &str, file_b: &str) -> bool {
        match (self.file_to_loc.get(file_a), self.file_to_loc.get(file_b)) {
            (Some((ca, _)), Some((cb, _))) => ca == cb,
            _ => false,
        }
    }

    pub(super) fn is_mod_ancestor(&self, ancestor: &str, descendant: &str) -> bool {
        let mut cur = descendant;
        let mut steps = 0usize;
        while let Some(parent) = self.mod_parent.get(cur) {
            if parent == ancestor {
                return true;
            }
            cur = parent.as_str();
            steps += 1;
            if steps > 64 {
                break;
            }
        }
        false
    }

    pub(super) fn resolve_path(
        &self,
        from_file: &str,
        raw: &str,
    ) -> Option<(String, Option<String>)> {
        let (curr_crate, curr_mod) = self.file_to_loc.get(from_file)?;
        let segs: Vec<&str> = raw.split("::").filter(|s| !s.is_empty()).collect();
        if segs.is_empty() {
            return None;
        }

        let (target_crate, base_mod, rest): (usize, Vec<String>, &[&str]) = match segs[0] {
            "crate" => (*curr_crate, Vec::new(), &segs[1..]),
            "self" => (*curr_crate, curr_mod.clone(), &segs[1..]),
            "super" => {
                let super_count = segs.iter().take_while(|&&s| s == "super").count();
                let keep = curr_mod.len().saturating_sub(super_count);
                (*curr_crate, curr_mod[..keep].to_vec(), &segs[super_count..])
            }
            first => {
                let mut child_probe = curr_mod.clone();
                child_probe.push(first.to_string());
                if self.crate_mods.contains_key(&(*curr_crate, child_probe)) {
                    (*curr_crate, curr_mod.clone(), &segs[..])
                } else if let Some(&ext_crate) = self.crate_name_to_id.get(first) {
                    (ext_crate, Vec::new(), &segs[1..])
                } else {
                    return None;
                }
            }
        };

        for k in (0..=rest.len()).rev() {
            let mut probe = base_mod.clone();
            probe.extend(rest[..k].iter().map(|s| (*s).to_string()));
            if let Some(target_file) = self.crate_mods.get(&(target_crate, probe)) {
                let sym = rest.get(k).map(|s| (*s).to_string());
                return Some((target_file.clone(), sym));
            }
        }
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_rust_mod_tree(
    crate_id: usize,
    file_path: &str,
    mod_path: Vec<String>,
    rs_map: &BTreeMap<String, &ObservedFile>,
    file_to_loc: &mut BTreeMap<String, (usize, Vec<String>)>,
    crate_mods: &mut BTreeMap<(usize, Vec<String>), String>,
    mod_parent: &mut BTreeMap<String, String>,
    visited: &mut BTreeSet<String>,
) {
    if !visited.insert(file_path.to_string()) {
        return;
    }
    file_to_loc
        .entry(file_path.to_string())
        .or_insert_with(|| (crate_id, mod_path.clone()));
    crate_mods
        .entry((crate_id, mod_path.clone()))
        .or_insert_with(|| file_path.to_string());

    let Some(file) = rs_map.get(file_path) else {
        return;
    };
    for decl in &file.modules {
        let Some(child_path) =
            resolve_mod_decl_file(file_path, &decl.name, decl.path_attr.as_deref(), rs_map)
        else {
            continue;
        };
        let mut child_mod = mod_path.clone();
        child_mod.push(decl.name.clone());
        mod_parent
            .entry(child_path.clone())
            .or_insert_with(|| file_path.to_string());
        walk_rust_mod_tree(
            crate_id,
            &child_path,
            child_mod,
            rs_map,
            file_to_loc,
            crate_mods,
            mod_parent,
            visited,
        );
    }
}

fn resolve_mod_decl_file(
    parent_file: &str,
    mod_name: &str,
    path_attr: Option<&str>,
    rs_map: &BTreeMap<String, &ObservedFile>,
) -> Option<String> {
    let dir = parent_dir(parent_file).unwrap_or_default();
    let file_name = parent_file.rsplit('/').next().unwrap_or(parent_file);
    let stem = file_name.strip_suffix(".rs").unwrap_or(file_name);
    let is_mod_root = matches!(file_name, "lib.rs" | "main.rs" | "mod.rs");

    if let Some(attr) = path_attr {
        let direct = join_rel_normalized(&dir, attr);
        if rs_map.contains_key(&direct) {
            return Some(direct);
        }
        if !is_mod_root {
            let sub_dir = if dir.is_empty() {
                stem.to_string()
            } else {
                format!("{dir}/{stem}")
            };
            let nested = join_rel_normalized(&sub_dir, attr);
            if rs_map.contains_key(&nested) {
                return Some(nested);
            }
        }
        return None;
    }

    let mut candidates = Vec::new();
    if is_mod_root {
        candidates.push(join_rel_normalized(&dir, &format!("{mod_name}.rs")));
        candidates.push(join_rel_normalized(&dir, &format!("{mod_name}/mod.rs")));
    } else {
        let sub_dir = if dir.is_empty() {
            stem.to_string()
        } else {
            format!("{dir}/{stem}")
        };
        candidates.push(join_rel_normalized(&sub_dir, &format!("{mod_name}.rs")));
        candidates.push(join_rel_normalized(&sub_dir, &format!("{mod_name}/mod.rs")));
        candidates.push(join_rel_normalized(&dir, &format!("{mod_name}.rs")));
    }

    candidates.into_iter().find(|c| rs_map.contains_key(c))
}

fn is_rust_file(file: &ObservedFile) -> bool {
    file.language.as_deref() == Some("rust")
        || (file.language.is_none() && file.path.ends_with(".rs"))
}

fn infer_rust_crate_name(lib_path: &str, project_name: &str) -> String {
    if let Some(before_src) = lib_path.strip_suffix("/src/lib.rs") {
        if let Some(dir_name) = before_src.rsplit('/').next() {
            if !dir_name.is_empty() {
                return sanitize_crate_ident(dir_name);
            }
        }
    }
    sanitize_crate_ident(project_name)
}

fn sanitize_crate_ident(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == '-' || c == ' ' { '_' } else { c })
        .collect()
}

fn parent_dir(path: &str) -> Option<String> {
    let (dir, _) = path.rsplit_once('/')?;
    if dir.is_empty() {
        None
    } else {
        Some(dir.to_string())
    }
}

fn find_src_prefix(path: &str) -> Option<String> {
    if let Some(idx) = path.find("/src/") {
        return Some(path[..idx + 4].to_string());
    }
    if path.starts_with("src/") {
        return Some("src".to_string());
    }
    parent_dir(path)
}

fn fallback_mod_path(path: &str, src_dir: &str) -> Vec<String> {
    let rel = if src_dir == "." {
        path
    } else {
        path.strip_prefix(&format!("{src_dir}/")).unwrap_or(path)
    };
    let no_ext = rel.strip_suffix(".rs").unwrap_or(rel);
    let mut segs: Vec<String> = no_ext
        .split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if segs.last().map(String::as_str) == Some("mod") {
        segs.pop();
    }
    segs
}

fn join_rel_normalized(base_dir: &str, rel: &str) -> String {
    let mut parts: Vec<String> = if base_dir.is_empty() || base_dir == "." {
        Vec::new()
    } else {
        base_dir
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .map(str::to_string)
            .collect()
    };
    let replaced = rel.replace('\\', "/");
    for seg in replaced.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other.to_string()),
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        normalize_rel_path(&parts.join("/"))
    }
}
