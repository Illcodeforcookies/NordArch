use super::scanner_rs_attrs::{impl_item_attrs, is_test_only_attrs, item_attrs, stmt_attrs, trait_item_attrs};
use crate::schema::{StateSignal, StateSignalKind};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Expr, Fields, GenericArgument, Item, PathArguments, StaticMutability, Type};

const FLAG_CLUSTER_THRESHOLD: usize = 4;

pub(super) fn extract_rs_state_signals(file: &syn::File) -> Vec<StateSignal> {
    if is_test_only_attrs(&file.attrs) {
        return Vec::new();
    }
    let mut collector = RsStateCollector::default();
    collector.visit_file(file);
    collector.signals.sort();
    collector.signals.dedup();
    collector.signals
}

#[derive(Default)]
struct RsStateCollector {
    signals: Vec<StateSignal>,
}

impl RsStateCollector {
    fn record_flag_cluster(&mut self, name: &str, line: usize, fields: &Fields) {
        let Fields::Named(named) = fields else {
            return;
        };
        let mut bool_names = Vec::new();
        for f in &named.named {
            if is_test_only_attrs(&f.attrs) {
                continue;
            }
            if is_bool_type(&f.ty) {
                if let Some(ident) = &f.ident {
                    bool_names.push(ident.to_string());
                }
            }
        }
        if bool_names.len() >= FLAG_CLUSTER_THRESHOLD {
            let preview: Vec<&str> = bool_names.iter().take(6).map(String::as_str).collect();
            self.signals.push(StateSignal {
                kind: StateSignalKind::FlagCluster,
                line,
                name: name.to_string(),
                detail: preview.join(", "),
                count: bool_names.len(),
            });
        }
    }

    fn check_env_clock_path(&mut self, path: &syn::Path) {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() < 2 {
            return;
        }
        let last = segs[segs.len() - 1].as_str();
        let prev = segs[segs.len() - 2].as_str();
        let matched = matches!(
            (prev, last),
            ("SystemTime", "now")
                | ("Instant", "now")
                | ("env", "var" | "var_os" | "vars" | "vars_os" | "set_var" | "remove_var")
                | ("rand", "random" | "thread_rng" | "rng")
        );
        if matched {
            let label = format!("{prev}::{last}");
            let line = path.span().start().line;
            self.signals.push(StateSignal {
                kind: StateSignalKind::EnvClockRandom,
                line,
                name: label.clone(),
                detail: label,
                count: 0,
            });
        }
    }
}

impl<'ast> Visit<'ast> for RsStateCollector {
    fn visit_item(&mut self, item: &'ast Item) {
        if let Some(attrs) = item_attrs(item) {
            if is_test_only_attrs(attrs) {
                return;
            }
        }
        match item {
            Item::Static(s) => {
                let name = s.ident.to_string();
                let line = s.span().start().line;
                if matches!(s.mutability, StaticMutability::Mut(_)) {
                    self.signals.push(StateSignal {
                        kind: StateSignalKind::GlobalMutable,
                        line,
                        name,
                        detail: "static mut".to_string(),
                        count: 0,
                    });
                } else if let Some(wrapper) = find_shared_state_type(&s.ty) {
                    self.signals.push(StateSignal {
                        kind: StateSignalKind::GlobalShared,
                        line,
                        name,
                        detail: format!("static {wrapper}"),
                        count: 0,
                    });
                }
                visit::visit_item_static(self, s);
            }
            Item::Struct(s) => {
                self.record_flag_cluster(&s.ident.to_string(), s.ident.span().start().line, &s.fields);
                visit::visit_item_struct(self, s);
            }
            _ => visit::visit_item(self, item),
        }
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        if let Some(attrs) = impl_item_attrs(item) {
            if is_test_only_attrs(attrs) {
                return;
            }
        }
        visit::visit_impl_item(self, item);
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        if let Some(attrs) = trait_item_attrs(item) {
            if is_test_only_attrs(attrs) {
                return;
            }
        }
        visit::visit_trait_item(self, item);
    }

    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        if let Some(attrs) = stmt_attrs(stmt) {
            if is_test_only_attrs(attrs) {
                return;
            }
        }
        visit::visit_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        if let Expr::Call(call) = expr {
            if let Expr::Path(ep) = call.func.as_ref() {
                self.check_env_clock_path(&ep.path);
            }
            for arg in &call.args {
                self.visit_expr(arg);
            }
            return;
        }
        if let Expr::Path(ep) = expr {
            self.check_env_clock_path(&ep.path);
            return;
        }
        visit::visit_expr(self, expr);
    }
}

fn is_bool_type(ty: &Type) -> bool {
    match ty {
        Type::Path(tp) => tp
            .qself
            .is_none()
            && tp.path.segments.last().is_some_and(|s| s.ident == "bool"),
        Type::Group(g) => is_bool_type(&g.elem),
        Type::Paren(p) => is_bool_type(&p.elem),
        _ => false,
    }
}

fn find_shared_state_type(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(tp) => {
            for seg in &tp.path.segments {
                let ident = seg.ident.to_string();
                if is_shared_wrapper_name(&ident) {
                    return Some(ident);
                }
                if let PathArguments::AngleBracketed(ab) = &seg.arguments {
                    for arg in &ab.args {
                        if let GenericArgument::Type(inner) = arg {
                            if let Some(found) = find_shared_state_type(inner) {
                                return Some(found);
                            }
                        }
                    }
                }
            }
            None
        }
        Type::Reference(r) => find_shared_state_type(&r.elem),
        Type::Group(g) => find_shared_state_type(&g.elem),
        Type::Paren(p) => find_shared_state_type(&p.elem),
        Type::Slice(s) => find_shared_state_type(&s.elem),
        Type::Array(a) => find_shared_state_type(&a.elem),
        Type::Tuple(t) => t.elems.iter().find_map(find_shared_state_type),
        _ => None,
    }
}

fn is_shared_wrapper_name(name: &str) -> bool {
    matches!(
        name,
        "Mutex"
            | "RwLock"
            | "OnceLock"
            | "LazyLock"
            | "Lazy"
            | "OnceCell"
            | "RefCell"
            | "Cell"
            | "DashMap"
            | "ThreadLocal"
    ) || name.starts_with("Atomic")
}
