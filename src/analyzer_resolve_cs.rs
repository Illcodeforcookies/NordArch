use crate::schema::{ArchSpec, ObservedFile};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct CsIndex {
    ns_type_to_files: BTreeMap<(String, String), Vec<String>>,
    ns_ext_to_files: BTreeMap<(String, String), Vec<String>>,
    ns_to_files: BTreeMap<String, Vec<String>>,
    file_namespaces: BTreeMap<String, Vec<String>>,
    file_cs_proj: BTreeMap<String, String>,
    file_partials: BTreeMap<String, BTreeSet<String>>,
    static_type_members: BTreeMap<String, BTreeSet<String>>,
    global_usings: Vec<GlobalUsingScope>,
    block_facades: BTreeMap<String, String>,
    file_to_block: BTreeMap<String, String>,
}

struct GlobalUsingScope {
    cs_proj: Option<String>,
    fallback_dir: String,
    imports: Vec<String>,
}

impl CsIndex {
    pub(super) fn build(spec: &ArchSpec, files: &[ObservedFile]) -> Self {
        let mut ns_type_to_files: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let mut ns_ext_to_files: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let mut ns_to_files: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut file_namespaces: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut file_cs_proj: BTreeMap<String, String> = BTreeMap::new();
        let mut file_partials: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut static_type_members: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut raw_globals: Vec<(String, String, Vec<String>)> = Vec::new();
        let mut block_facades: BTreeMap<String, String> = BTreeMap::new();
        let mut file_to_block: BTreeMap<String, String> = BTreeMap::new();

        for b in &spec.blocks {
            if let Some(fac) = &b.facade {
                block_facades.insert(b.id.clone(), fac.clone());
            }
        }

        for f in files {
            if !is_csharp_or_axaml_file(f) {
                continue;
            }
            if let Some(bid) = &f.block_id {
                file_to_block.insert(f.path.clone(), bid.clone());
            }
            if is_axaml_file(f) {
                continue;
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
                    Some("cs_proj") => {
                        file_cs_proj.insert(f.path.clone(), m.name.clone());
                    }
                    Some("cs_partial") => {
                        file_partials
                            .entry(f.path.clone())
                            .or_default()
                            .insert(m.name.clone());
                    }
                    Some("cs_static_member") => {
                        if let Some((full_type, member)) = m.name.rsplit_once("::") {
                            static_type_members
                                .entry(full_type.to_string())
                                .or_default()
                                .insert(member.to_string());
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
                raw_globals.push((f.path.clone(), project_scope_dir(&f.path), globals));
            }
        }

        let global_usings = raw_globals
            .into_iter()
            .map(|(path, fallback_dir, imports)| GlobalUsingScope {
                cs_proj: file_cs_proj.get(&path).cloned(),
                fallback_dir,
                imports,
            })
            .collect();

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
            file_cs_proj,
            file_partials,
            static_type_members,
            global_usings,
            block_facades,
            file_to_block,
        }
    }

    pub(super) fn resolve_file_edges(&self, file: &ObservedFile) -> Vec<String> {
        let mut visible_ns: Vec<String> = Vec::new();
        let mut visible_seen: BTreeSet<String> = BTreeSet::new();
        let mut explicit_usings: BTreeSet<String> = BTreeSet::new();
        let mut explicit_statics: BTreeSet<String> = BTreeSet::new();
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

        let is_axaml = is_axaml_file(file);
        if is_axaml {
            push_unique(&mut visible_ns, &mut visible_seen, "");
        }
        let target_proj = self.file_cs_proj.get(&file.path).map(String::as_str);

        if !is_axaml {
            for imp in &file.imports {
                if let Some(ns) = imp
                    .strip_prefix("using::")
                    .or_else(|| imp.strip_prefix("global_using::"))
                {
                    explicit_usings.insert(ns.to_string());
                } else if let Some(st) = imp
                    .strip_prefix("static::")
                    .or_else(|| imp.strip_prefix("global_static::"))
                {
                    explicit_statics.insert(st.to_string());
                }
            }
        }

        let mut active_imports: Vec<&str> = Vec::new();
        if !is_axaml {
            for scope in &self.global_usings {
                if in_global_scope(target_proj, &file.path, scope) {
                    for g in &scope.imports {
                        active_imports.push(g.as_str());
                    }
                }
            }
        }
        active_imports.extend(file.imports.iter().map(String::as_str));

        for imp in &active_imports {
            if let Some(ns) = imp
                .strip_prefix("using::")
                .or_else(|| imp.strip_prefix("global_using::"))
                .or_else(|| imp.strip_prefix("csproj_using::"))
            {
                push_unique(&mut visible_ns, &mut visible_seen, ns);
            } else if let Some(st) = imp
                .strip_prefix("static::")
                .or_else(|| imp.strip_prefix("global_static::"))
                .or_else(|| imp.strip_prefix("csproj_static::"))
            {
                statics.push(st.to_string());
            } else if let Some(al) = imp
                .strip_prefix("alias::")
                .or_else(|| imp.strip_prefix("global_alias::"))
                .or_else(|| imp.strip_prefix("csproj_alias::"))
            {
                if let Some((alias, target)) = al.split_once('=') {
                    aliases.insert(alias.to_string(), target.to_string());
                }
            }
        }

        let mut targets: BTreeSet<String> = BTreeSet::new();
        let from_block = self.file_to_block.get(&file.path).map(String::as_str);

        // 1. `using static Ns.Type;` (egen deklaration eller faktiskt använd statisk medlem från ärvd/csproj static)
        let used_idents: BTreeSet<&str> = file
            .imports
            .iter()
            .filter_map(|imp| imp.strip_prefix("type::").or_else(|| imp.strip_prefix("call::")))
            .collect();
        for st in &statics {
            let is_explicit = explicit_statics.contains(st);
            let uses_member = is_explicit
                || self
                    .static_type_members
                    .get(st)
                    .is_some_and(|members| members.iter().any(|m| used_idents.contains(m.as_str())));
            if !uses_member {
                continue;
            }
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

        targets
            .into_iter()
            .filter(|t| t != &file.path && !self.shares_partial_in_same_block(&file.path, t))
            .collect()
    }

    fn shares_partial_in_same_block(&self, from: &str, to: &str) -> bool {
        let from_block = self.file_to_block.get(from).map(String::as_str);
        let to_block = self.file_to_block.get(to).map(String::as_str);
        if from_block != to_block {
            return false;
        }
        let (Some(fp), Some(tp)) = (self.file_partials.get(from), self.file_partials.get(to)) else {
            return false;
        };
        fp.iter().any(|k| tp.contains(k))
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
        let expected_axaml_cs = format!("{type_name}.axaml.cs");
        for (bid, group) in by_block {
            // För `partial class` (flera filer i samma kloss med samma typnamn):
            // välj klossens fasad, `<Type>.cs` eller `<Type>.axaml.cs` för att undvika falska cirklar och skenbara fasadbrott.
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
            .or_else(|| {
                group
                    .iter()
                    .copied()
                    .find(|g| g.rsplit('/').next() == Some(expected_axaml_cs.as_str()))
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

fn is_csharp_or_axaml_file(file: &ObservedFile) -> bool {
    matches!(file.language.as_deref(), Some("csharp") | Some("axaml"))
        || (file.language.is_none()
            && (file.path.to_ascii_lowercase().ends_with(".cs")
                || file.path.to_ascii_lowercase().ends_with(".axaml")))
}

fn is_axaml_file(file: &ObservedFile) -> bool {
    file.language.as_deref() == Some("axaml")
        || (file.language.is_none() && file.path.to_ascii_lowercase().ends_with(".axaml"))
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

fn in_global_scope(
    target_proj: Option<&str>,
    target_path: &str,
    scope: &GlobalUsingScope,
) -> bool {
    match (&scope.cs_proj, target_proj) {
        (Some(src_proj), Some(tgt_proj)) => src_proj == tgt_proj,
        (Some(_), None) | (None, Some(_)) => false,
        (None, None) => {
            scope.fallback_dir == "." || target_path.starts_with(&format!("{}/", scope.fallback_dir))
        }
    }
}
