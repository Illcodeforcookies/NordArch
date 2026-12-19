use super::scanner_rs_attrs::{
    expr_attrs, impl_item_attrs, is_test_only_attrs, item_attrs, stmt_attrs, trait_item_attrs,
};
use crate::schema::normalize_ref_idents;
use std::collections::BTreeSet;
use syn::visit::{self, Visit};
use syn::{Item, UseTree};

const IGNORED_RUST_IDENTS: &[&str] = &[
    "self", "Self", "super", "crate", "std", "core", "alloc", "Ok", "Err", "Some", "None", "true",
    "false", "bool", "char", "str", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16",
    "u32", "u64", "u128", "usize", "f16", "f32", "f64", "f128", "String", "Vec", "Option",
    "Result", "Box", "Arc", "Rc", "BTreeMap", "BTreeSet", "HashMap", "HashSet",
];

pub(super) fn extract_rust_refs(file: &syn::File) -> Vec<String> {
    if is_test_only_attrs(&file.attrs) {
        return Vec::new();
    }
    let mut visitor = RsRefVisitor {
        refs: BTreeSet::new(),
    };
    visitor.visit_file(file);
    normalize_ref_idents(visitor.refs)
}

struct RsRefVisitor {
    refs: BTreeSet<String>,
}

impl RsRefVisitor {
    fn record_ident(&mut self, ident: &str) {
        if ident.len() >= 2 && !IGNORED_RUST_IDENTS.contains(&ident) {
            self.refs.insert(ident.to_string());
        }
    }

    fn collect_use_tree(&mut self, tree: &UseTree) {
        match tree {
            UseTree::Path(p) => self.collect_use_tree(&p.tree),
            UseTree::Name(n) => self.record_ident(&n.ident.to_string()),
            UseTree::Rename(r) => {
                self.record_ident(&r.ident.to_string());
                self.record_ident(&r.rename.to_string());
            }
            UseTree::Group(g) => {
                for item in &g.items {
                    self.collect_use_tree(item);
                }
            }
            UseTree::Glob(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for RsRefVisitor {
    fn visit_item(&mut self, item: &'ast Item) {
        if item_attrs(item).is_some_and(is_test_only_attrs) {
            return;
        }
        if let Item::Use(u) = item {
            self.collect_use_tree(&u.tree);
            return;
        }
        visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        if impl_item_attrs(item).is_some_and(is_test_only_attrs) {
            return;
        }
        visit::visit_impl_item(self, item);
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        if trait_item_attrs(item).is_some_and(is_test_only_attrs) {
            return;
        }
        visit::visit_trait_item(self, item);
    }

    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        if stmt_attrs(stmt).is_some_and(is_test_only_attrs) {
            return;
        }
        visit::visit_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'ast syn::Expr) {
        if expr_attrs(expr).is_some_and(is_test_only_attrs) {
            return;
        }
        visit::visit_expr(self, expr);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        for seg in &path.segments {
            self.record_ident(&seg.ident.to_string());
        }
        visit::visit_path(self, path);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.record_ident(&call.method.to_string());
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_field(&mut self, field: &'ast syn::ExprField) {
        if let syn::Member::Named(id) = &field.member {
            self.record_ident(&id.to_string());
        }
        visit::visit_expr_field(self, field);
    }
}
