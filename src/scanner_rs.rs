use crate::schema::{
    normalize_rel_path, strip_utf8_bom, ModuleDecl, ReexportRef, ScanError, ScanResult,
};
use std::collections::{BTreeMap, BTreeSet};
use syn::visit::{self, Visit};
use syn::{Item, Path, QSelf, UseTree, Visibility};

#[path = "scanner_rs_attrs.rs"]
mod scanner_rs_attrs;
#[path = "scanner_rs_contracts.rs"]
mod scanner_rs_contracts;
#[path = "scanner_rs_dupes.rs"]
mod scanner_rs_dupes;
#[path = "scanner_rs_refs.rs"]
mod scanner_rs_refs;
#[path = "scanner_rs_state.rs"]
mod scanner_rs_state;

use scanner_rs_attrs::{
    expr_attrs, extract_path_attr, impl_item_attrs, is_test_only_attrs, item_attrs, stmt_attrs,
    trait_item_attrs,
};

const RUST_PRIMITIVES: &[&str] = &[
    "bool", "char", "str", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64",
    "u128", "usize", "f16", "f32", "f64", "f128",
];

pub fn scan_rust_source(rel_path: &str, source: &str) -> Result<ScanResult, ScanError> {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(source);
    let file = syn::parse_file(clean)
        .map_err(|e| ScanError::new(&norm_path, format!("Ogiltig Rust-syntax: {e}")))?;

    let mut collector = RustCollector::default();
    collector.visit_file(&file);
    collector.resolve_inline_paths();

    let contracts = scanner_rs_contracts::extract_rs_contracts(clean, &file);
    let functions = scanner_rs_dupes::extract_rs_functions(&file);
    let refs = scanner_rs_refs::extract_rust_refs(&file);
    let state_signals = scanner_rs_state::extract_rs_state_signals(&file);
    Ok(ScanResult {
        path: norm_path,
        language: "rust".to_string(),
        imports: collector.imports.into_iter().collect(),
        reexports: collector.reexports.into_iter().collect(),
        modules: collector.modules.into_iter().collect(),
        symbols: collector.symbols.into_iter().collect(),
        contracts,
        functions,
        refs,
        state_signals,
        ignored_test_items: collector.ignored_test_items,
    })
}

#[derive(Default)]
struct RustCollector {
    imports: BTreeSet<String>,
    reexports: BTreeSet<ReexportRef>,
    modules: BTreeSet<ModuleDecl>,
    symbols: BTreeSet<String>,
    use_aliases: BTreeMap<String, String>,
    inline_mods: BTreeSet<String>,
    child_mods: BTreeSet<String>,
    raw_inline_paths: Vec<(usize, Vec<String>)>,
    ignored_test_items: usize,
    fn_depth: usize,
    inline_mod_depth: usize,
}

impl RustCollector {
    fn record_symbol(&mut self, name: String) {
        if self.fn_depth == 0 && name != "_" && !name.is_empty() {
            self.symbols.insert(name);
        }
    }

    fn record_use(&mut self, vis: &Visibility, tree: &UseTree) {
        let mut expanded = Vec::new();
        let mut prefix = Vec::new();
        flatten_use_tree(tree, &mut prefix, &mut expanded);

        let is_reexport = !matches!(vis, Visibility::Inherited);
        for (raw_path, alias) in expanded {
            let local_name = alias
                .as_deref()
                .or_else(|| raw_path.rsplit("::").next())
                .filter(|n| *n != "*" && *n != "_");

            let Some(norm_path) = normalize_for_inline_depth(&raw_path, self.inline_mod_depth)
            else {
                // Pekar inuti samma fil via `super::` / `self::` i inline-modul.
                if let Some(local) = local_name {
                    self.inline_mods.insert(local.to_string());
                }
                continue;
            };

            if let Some(local) = local_name {
                self.use_aliases
                    .entry(local.to_string())
                    .or_insert_with(|| norm_path.clone());
            }

            if is_reexport {
                self.reexports.insert(split_rust_reexport(&norm_path, alias));
            } else {
                self.imports.insert(norm_path);
            }
        }
    }

    fn queue_path(&mut self, path: &Path, limit: Option<usize>) {
        let take_n = limit.unwrap_or(path.segments.len());
        if take_n < 2 {
            return;
        }
        let segs: Vec<String> = path
            .segments
            .iter()
            .take(take_n)
            .map(|s| s.ident.to_string())
            .collect();
        self.raw_inline_paths.push((self.inline_mod_depth, segs));
    }

    fn queue_maybe_qself_path(&mut self, qself: &Option<QSelf>, path: &Path) {
        match qself {
            None => self.queue_path(path, None),
            Some(qs) if qs.position > 0 => self.queue_path(path, Some(qs.position)),
            Some(_) => {}
        }
    }

    fn resolve_inline_paths(&mut self) {
        let queued = std::mem::take(&mut self.raw_inline_paths);
        for (depth, raw_segs) in queued {
            let joined = raw_segs.join("::");
            let Some(adjusted) = normalize_for_inline_depth(&joined, depth) else {
                continue;
            };
            let parts: Vec<&str> = adjusted.split("::").collect();
            if parts.len() < 2 {
                continue;
            }
            let first = parts[0];
            if is_std_or_builtin_root(first) {
                continue;
            }
            let starts_lower = first.chars().next().is_some_and(|c| c.is_ascii_lowercase());
            if !matches!(first, "crate" | "super" | "self") && !starts_lower {
                continue;
            }

            let resolved_parts: Vec<String> = if let Some(target) = self.use_aliases.get(first) {
                let target_root = target.split("::").next().unwrap_or(target);
                if is_std_or_builtin_root(target_root) {
                    continue;
                }
                let mut expanded: Vec<String> = target.split("::").map(str::to_string).collect();
                expanded.extend(parts[1..].iter().map(|s| (*s).to_string()));
                expanded
            } else if self.inline_mods.contains(first) {
                // Referens till lokal inline-modul eller lokal bindning i samma fil.
                continue;
            } else if self.child_mods.contains(first) {
                let mut expanded = vec!["self".to_string()];
                expanded.extend(parts.into_iter().map(str::to_string));
                expanded
            } else {
                parts.into_iter().map(str::to_string).collect()
            };

            let mut trimmed = Vec::new();
            for seg in resolved_parts {
                let is_type_name = seg.chars().next().is_some_and(|c| c.is_ascii_uppercase());
                trimmed.push(seg);
                // Avsluta direkt efter första typnamnet så `crate::Foo::new` blir `crate::Foo`.
                if is_type_name {
                    break;
                }
            }
            if trimmed.len() >= 2 {
                self.imports.insert(trimmed.join("::"));
            }
        }
    }
}

impl<'ast> Visit<'ast> for RustCollector {
    fn visit_file(&mut self, file: &'ast syn::File) {
        if is_test_only_attrs(&file.attrs) {
            self.ignored_test_items += 1;
            return;
        }
        visit::visit_file(self, file);
    }

    fn visit_item(&mut self, item: &'ast Item) {
        if let Some(attrs) = item_attrs(item) {
            if is_test_only_attrs(attrs) {
                self.ignored_test_items += 1;
                return;
            }
        }

        match item {
            Item::Use(u) => self.record_use(&u.vis, &u.tree),
            Item::ExternCrate(ec) => {
                let name = ec.ident.to_string();
                let local = ec
                    .rename
                    .as_ref()
                    .map(|(_, alias)| alias.to_string())
                    .unwrap_or_else(|| name.clone());
                self.use_aliases.entry(local).or_insert_with(|| name.clone());
                self.imports.insert(name);
            }
            Item::Mod(m) => {
                let name = m.ident.to_string();
                if m.content.is_none() {
                    self.child_mods.insert(name.clone());
                    self.modules.insert(ModuleDecl {
                        name,
                        is_pub: matches!(m.vis, Visibility::Public(_)),
                        path_attr: extract_path_attr(&m.attrs),
                    });
                } else {
                    self.inline_mods.insert(name);
                    self.inline_mod_depth += 1;
                    visit::visit_item_mod(self, m);
                    self.inline_mod_depth -= 1;
                }
            }
            Item::Impl(imp) => {
                if let Some((trait_path, _)) = &imp.trait_ {
                    self.queue_path(trait_path, None);
                }
                visit::visit_item_impl(self, imp);
            }
            Item::Fn(f) => {
                self.record_symbol(f.sig.ident.to_string());
                self.fn_depth += 1;
                visit::visit_item_fn(self, f);
                self.fn_depth -= 1;
            }
            Item::Struct(s) => {
                self.record_symbol(s.ident.to_string());
                visit::visit_item_struct(self, s);
            }
            Item::Enum(e) => {
                self.record_symbol(e.ident.to_string());
                visit::visit_item_enum(self, e);
            }
            Item::Trait(t) => {
                self.record_symbol(t.ident.to_string());
                visit::visit_item_trait(self, t);
            }
            Item::Type(t) => {
                self.record_symbol(t.ident.to_string());
                visit::visit_item_type(self, t);
            }
            Item::Const(c) => {
                self.record_symbol(c.ident.to_string());
                visit::visit_item_const(self, c);
            }
            Item::Static(s) => {
                self.record_symbol(s.ident.to_string());
                visit::visit_item_static(self, s);
            }
            Item::Union(u) => {
                self.record_symbol(u.ident.to_string());
                visit::visit_item_union(self, u);
            }
            Item::Macro(m) => {
                if let Some(ident) = &m.ident {
                    self.record_symbol(ident.to_string());
                }
            }
            _ => visit::visit_item(self, item),
        }
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        if let Some(attrs) = impl_item_attrs(item) {
            if is_test_only_attrs(attrs) {
                self.ignored_test_items += 1;
                return;
            }
        }
        self.fn_depth += 1;
        visit::visit_impl_item(self, item);
        self.fn_depth -= 1;
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        if let Some(attrs) = trait_item_attrs(item) {
            if is_test_only_attrs(attrs) {
                self.ignored_test_items += 1;
                return;
            }
        }
        self.fn_depth += 1;
        visit::visit_trait_item(self, item);
        self.fn_depth -= 1;
    }

    fn visit_field(&mut self, field: &'ast syn::Field) {
        if is_test_only_attrs(&field.attrs) {
            self.ignored_test_items += 1;
            return;
        }
        visit::visit_field(self, field);
    }

    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        if is_test_only_attrs(&variant.attrs) {
            self.ignored_test_items += 1;
            return;
        }
        visit::visit_variant(self, variant);
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        if is_test_only_attrs(&arm.attrs) {
            self.ignored_test_items += 1;
            return;
        }
        visit::visit_arm(self, arm);
    }

    fn visit_field_value(&mut self, fv: &'ast syn::FieldValue) {
        if is_test_only_attrs(&fv.attrs) {
            self.ignored_test_items += 1;
            return;
        }
        visit::visit_field_value(self, fv);
    }

    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        if let Some(attrs) = stmt_attrs(stmt) {
            if is_test_only_attrs(attrs) {
                self.ignored_test_items += 1;
                return;
            }
        }
        visit::visit_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'ast syn::Expr) {
        if let Some(attrs) = expr_attrs(expr) {
            if is_test_only_attrs(attrs) {
                self.ignored_test_items += 1;
                return;
            }
        }
        visit::visit_expr(self, expr);
    }

    fn visit_expr_path(&mut self, expr: &'ast syn::ExprPath) {
        self.queue_maybe_qself_path(&expr.qself, &expr.path);
        visit::visit_expr_path(self, expr);
    }

    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        self.queue_maybe_qself_path(&ty.qself, &ty.path);
        visit::visit_type_path(self, ty);
    }

    fn visit_expr_struct(&mut self, expr: &'ast syn::ExprStruct) {
        self.queue_maybe_qself_path(&expr.qself, &expr.path);
        visit::visit_expr_struct(self, expr);
    }

    fn visit_pat_struct(&mut self, pat: &'ast syn::PatStruct) {
        self.queue_maybe_qself_path(&pat.qself, &pat.path);
        visit::visit_pat_struct(self, pat);
    }

    fn visit_pat_tuple_struct(&mut self, pat: &'ast syn::PatTupleStruct) {
        self.queue_maybe_qself_path(&pat.qself, &pat.path);
        visit::visit_pat_tuple_struct(self, pat);
    }

    fn visit_trait_bound(&mut self, bound: &'ast syn::TraitBound) {
        self.queue_path(&bound.path, None);
        visit::visit_trait_bound(self, bound);
    }
}

fn is_std_or_builtin_root(seg: &str) -> bool {
    matches!(seg, "std" | "core" | "alloc" | "Self") || RUST_PRIMITIVES.contains(&seg)
}

fn normalize_for_inline_depth(path: &str, depth: usize) -> Option<String> {
    if depth == 0 {
        return Some(path.to_string());
    }
    let parts: Vec<&str> = path.split("::").collect();
    let &first = parts.first()?;
    if first == "self" {
        return None;
    }
    let super_count = parts.iter().take_while(|&&s| s == "super").count();
    if super_count == 0 {
        return Some(path.to_string());
    }
    if super_count <= depth {
        return None;
    }
    Some(parts[depth..].join("::"))
}

fn flatten_use_tree(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    out: &mut Vec<(String, Option<String>)>,
) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            flatten_use_tree(&p.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(n) => {
            let ident = n.ident.to_string();
            if ident == "self" {
                if !prefix.is_empty() {
                    out.push((prefix.join("::"), None));
                }
            } else {
                let mut full = prefix.clone();
                full.push(ident);
                out.push((full.join("::"), None));
            }
        }
        UseTree::Rename(r) => {
            let ident = r.ident.to_string();
            let rename = r.rename.to_string();
            if ident == "self" {
                if !prefix.is_empty() {
                    out.push((prefix.join("::"), Some(rename)));
                }
            } else {
                let mut full = prefix.clone();
                full.push(ident);
                out.push((full.join("::"), Some(rename)));
            }
        }
        UseTree::Glob(_) => {
            let mut full = prefix.clone();
            full.push("*".to_string());
            out.push((full.join("::"), None));
        }
        UseTree::Group(g) => {
            for item in &g.items {
                flatten_use_tree(item, prefix, out);
            }
        }
    }
}

fn split_rust_reexport(path: &str, alias: Option<String>) -> ReexportRef {
    if let Some((source, sym)) = path.rsplit_once("::") {
        let clean_alias = alias.filter(|a| a != sym);
        ReexportRef {
            source: source.to_string(),
            symbol: Some(sym.to_string()),
            alias: clean_alias,
        }
    } else {
        let clean_alias = alias.filter(|a| a != path);
        ReexportRef {
            source: path.to_string(),
            symbol: None,
            alias: clean_alias,
        }
    }
}
