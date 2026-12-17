use crate::schema::{ArchSpec, ObservedFile};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct CsIndex {
    ns_type_to_files: BTreeMap<(String, String), Vec<String>>,
    ns_ext_to_files: BTreeMap<(String, String), Vec<String>>,
    ns_to_files: BTreeMap<String, Vec<String>>,
    file_namespaces: BTreeMap<String, Vec<String>>,
    global_usings: Vec<(String, Vec<String>)>,
    block_facades: BTreeMap<String, String>,
    file_to_block: BTreeMap<String, String>,
}

impl CsIndex {
    pub(super) fn build(spec: &ArchSpec, files: &[ObservedFile]) -> Self {
        let mut ns_type_to_files: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let mut ns_ext_to_files: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let mut ns_to_files: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut file_namespaces: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut global_usings: Vec<(String, Vec<String>)> = Vec::new();
        let mut block_facades: BTreeMap<String, String> = BTreeMap::new();
        let mut file_to_block: BTreeMap<String, String> = BTreeMap::new();

        for b in &spec.blocks {
            if let Some(fac) = &b.facade {
                block_facades.insert(b.id.clone(), fac.clone());
            }
        }

        for f in files {
            if !is_csharp_file(f) {
                continue;
            }
            if let Some(bid) = &f.block_id {
                file_to_block.insert(f.path.clone(), bid.clone());
            }

            let mut file_ns = Vec::new();
            for m in &f.modules {
                match m.path_attr.as_deref() {
                    Some("cs_ns") => {
                        file_ns.push(m.name.clone());
                        ns_to_files
                            .entry(m.name.clone())
                            .or_default()
                            .push(f.path.clone());
                    }
                    Some("cs_ext") => {
                        if let Some((ns, method)) = m.name.rsplit_once("::") {
                            ns_ext_to_files
                                .entry((ns.to_string(), method.to_string()))
                                .or_default()
                                .push(f.path.clone());
                        }
                    }
                    _ => {}
                }
            }
            if file_ns.is_empty() {
                file_ns.push(String::new());
                ns_to_files.entry(String::new()).or_default().push(f.path.clone());
            }

            for ns in &file_ns {
                for sym in &f.symbols {
                    ns_type_to_files
                        .entry((ns.clone(), sym.clone()))
                        .or_default()
                        .push(f.path.clone());
                }
            }
            file_namespaces.insert(f.path.clone(), file_ns);

            let globals: Vec<String> = f
                .imports
                .iter()
                .filter(|imp| {
                    imp.starts_with("global_using::")
                        || imp.starts_with("global_static::")
                        || imp.starts_with("global_alias::")
                })
                .cloned()
                .collect();
            if !globals.is_empty() {
                let scope_dir = project_scope_dir(&f.path);
                global_usings.push((scope_dir, globals));
            }
        }

        for list in ns_type_to_files.values_mut() {
            list.sort();
            list.dedup();
        }
        for list in ns_ext_to_files.values_mut() {
            list.sort();
            list.dedup();
        }
        for list in ns_to_files.values_mut() {
            list.sort();
            list.dedup();
        }

        Self {
            ns_type_to_files,
            ns_ext_to_files,
            ns_to_files,
            file_namespaces,
            global_usings,
            block_facades,
            file_to_block,
        }
    }

    pub(super) fn resolve_file_edges(&self, file: &ObservedFile) -> Vec<String> {
        let mut visible_ns: Vec<String> = Vec::new();
        let mut visible_seen: BTreeSet<String> = BTreeSet::new();
        let mut explicit_usings: BTreeSet<String> = BTreeSet::new();
        let mut matched_usings: BTreeSet<String> = BTreeSet::new();
        let mut aliases: BTreeMap<String, String> = BTreeMap::new();
        let mut statics: Vec<String> = Vec::new();

        if let Some(own_list) = self.file_namespaces.get(&file.path) {
            for ns in own_list {
                push_unique(&mut visible_ns, &mut visible_seen, ns);
                let mut cur = ns.as_str();
                while let Some((parent, _)) = cur.rsplit_once('.') {
                    push_unique(&mut visible_ns, &mut visible_seen, parent);
                    cur = parent;
                }
                push_unique(&mut visible_ns, &mut visible_seen, "");
            }
        }

        let mut active_imports: Vec<&str> = file.imports.iter().map(String::as_str).collect();
        for (scope_dir, g_list) in &self.global_usings {
            if in_global_scope(&file.path, scope_dir) {
                for g in g_list {
                    active_imports.push(g.as_str());
                }
            }
        }

        for imp in &active_imports {
            if let Some(ns) = imp
                .strip_prefix("using::")
                .or_else(|| imp.strip_prefix("global_using::"))
            {
                push_unique(&mut visible_ns, &mut visible_seen, ns);
                explicit_usings.insert(ns.to_string());
            } else if let Some(st) = imp
                .strip_prefix("static::")
                .or_else(|| imp.strip_prefix("global_static::"))
            {
                statics.push(st.to_string());
            } else if let Some(al) = imp
                .strip_prefix("alias::")
                .or_else(|| imp.strip_prefix("global_alias::"))
            {
                if let Some((alias, target)) = al.split_once('=') {
                    aliases.insert(alias.to_string(), target.to_string());
                }
            }
        }

        let mut targets: BTreeSet<String> = BTreeSet::new();
        let from_block = self.file_to_block.get(&file.path).map(String::as_str);

        // 1. `using static Ns.Type;`
        for st in &statics {
            if let Some((ns, ty)) = st.rsplit_once('.') {
                if let Some(files) = self.ns_type_to_files.get(&(ns.to_string(), ty.to_string())) {
                    self.add_type_targets(files, ty, &file.path, &mut targets);
                    matched_usings.insert(ns.to_string());
                }
            }
        }

        // 2. Kvalificerade `ref::A.B.C`
        for imp in &file.imports {
            let Some(qname) = imp.strip_prefix("ref::") else {
                continue;
            };
            let first = qname.split('.').next().unwrap_or("");
            if let Some(aliased) = aliases.get(first) {
                self.resolve_qualified_target(
                    aliased,
                    &file.path,
                    &mut targets,
                    &mut matched_usings,
                );
                continue;
            }
            self.resolve_qualified_target(
                qname,
                &file.path,
                &mut targets,
                &mut matched_usings,
            );
        }

        // 3. Typ- och aliasreferenser `type::Ident`
        for imp in &file.imports {
            let Some(ident) = imp.strip_prefix("type::") else {
                continue;
            };
            if let Some(aliased) = aliases.get(ident) {
                self.resolve_qualified_target(
                    aliased,
                    &file.path,
                    &mut targets,
                    &mut matched_usings,
                );
                continue;
            }
            for ns in &visible_ns {
                if let Some(files) = self.ns_type_to_files.get(&(ns.clone(), ident.to_string())) {
                    self.add_type_targets(files, ident, &file.path, &mut targets);
                    matched_usings.insert(ns.clone());
                }
            }
        }

        // 4. Extensionsmetoder `call::Method`
        for imp in &file.imports {
            let Some(method) = imp.strip_prefix("call::") else {
                continue;
            };
            for ns in &visible_ns {
                if let Some(files) = self.ns_ext_to_files.get(&(ns.clone(), method.to_string())) {
                    for f in files {
                        if f != &file.path {
                            targets.insert(f.clone());
                        }
                    }
                    matched_usings.insert(ns.clone());
                }
            }
        }

        // 5. Anti-falsk-grön spärr för oanvänd explicit `using::Ns;`
        for ns in &explicit_usings {
            if matched_usings.contains(ns) {
                continue;
            }
            let Some(ns_files) = self.ns_to_files.get(ns) else {
                continue;
            };
            let mut by_other_block: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            for cand in ns_files {
                if cand == &file.path {
                    continue;
                }
                let cand_block = self.file_to_block.get(cand).map(String::as_str).unwrap_or("");
                if !cand_block.is_empty() && Some(cand_block) == from_block {
                    continue;
                }
                by_other_block.entry(cand_block).or_default().push(cand.as_str());
            }
            for (other_bid, cand_files) in by_other_block {
                let rep = self
                    .block_facades
                    .get(other_bid)
                    .filter(|fac| cand_files.contains(&fac.as_str()))
                    .map(String::as_str)
                    .or_else(|| cand_files.first().copied());
                if let Some(chosen) = rep {
                    targets.insert(chosen.to_string());
                }
            }
        }

        targets.into_iter().collect()
    }

    fn resolve_qualified_target(
        &self,
        qname: &str,
        from_file: &str,
        targets: &mut BTreeSet<String>,
        matched_usings: &mut BTreeSet<String>,
    ) {
        let segs: Vec<&str> = qname.split('.').collect();
        for split_at in (1..segs.len()).rev() {
            let ns = segs[..split_at].join(".");
            let ty = segs[split_at];
            if let Some(files) = self.ns_type_to_files.get(&(ns.clone(), ty.to_string())) {
                self.add_type_targets(files, ty, from_file, targets);
                matched_usings.insert(ns);
                return;
            }
        }
    }

    fn add_type_targets(
        &self,
        files: &[String],
        type_name: &str,
        from_file: &str,
        targets: &mut BTreeSet<String>,
    ) {
        if files.len() <= 1 {
            if let Some(f) = files.first() {
                if f != from_file {
                    targets.insert(f.clone());
                }
            }
            return;
        }
        // Vid `partial class` inom samma kloss: välj endast huvudfil (fasad / `<Type>.cs`) för att undvika skencirklar.
        let mut by_block: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for f in files {
            let bid = self.file_to_block.get(f).map(String::as_str).unwrap_or("");
            by_block.entry(bid).or_default().push(f.as_str());
        }
        let expected_name = format!("{type_name}.cs");
        for (bid, group) in by_block {
            // För `partial class` (flera filer i samma kloss med samma typnamn):
            // välj klossens fasad eller `<Type>.cs` för att undvika falska cirklar och skenbara fasadbrott.
            let primary = if !bid.is_empty() {
                self.block_facades
                    .get(bid)
                    .filter(|fac| group.contains(&fac.as_str()))
                    .map(String::as_str)
            } else {
                None
            }
            .or_else(|| {
                group
                    .iter()
                    .copied()
                    .find(|g| g.rsplit('/').next() == Some(expected_name.as_str()))
            })
            .or_else(|| group.first().copied());
            if let Some(chosen) = primary {
                if chosen != from_file {
                    targets.insert(chosen.to_string());
                }
            }
        }
    }
}

fn is_csharp_file(file: &ObservedFile) -> bool {
    file.language.as_deref() == Some("csharp")
        || (file.language.is_none() && file.path.to_ascii_lowercase().ends_with(".cs"))
}

fn push_unique(list: &mut Vec<String>, seen: &mut BTreeSet<String>, val: &str) {
    if seen.insert(val.to_string()) {
        list.push(val.to_string());
    }
}

fn project_scope_dir(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((dir, _)) if !dir.is_empty() => dir.to_string(),
        _ => ".".to_string(),
    }
}

fn in_global_scope(file_path: &str, scope_dir: &str) -> bool {
    if scope_dir == "." {
        return true;
    }
    file_path.starts_with(&format!("{scope_dir}/"))
}
