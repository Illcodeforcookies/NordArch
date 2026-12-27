use crate::schema::{LineIndex, StateSignal, StateSignalKind};
use rustpython_parser::ast::{self, Ranged};
use std::collections::BTreeSet;

const FLAG_CLUSTER_THRESHOLD: usize = 4;

pub(super) fn extract_py_state_signals(source: &str, suite: &[ast::Stmt]) -> Vec<StateSignal> {
    let index = LineIndex::from_source(source);
    let mut ctx = PyStateCollector {
        index: &index,
        signals: Vec::new(),
    };
    ctx.collect_module_globals(suite);
    ctx.walk_suite(suite);
    ctx.signals.sort();
    ctx.signals.dedup();
    ctx.signals
}

struct PyStateCollector<'a> {
    index: &'a LineIndex<'a>,
    signals: Vec<StateSignal>,
}

impl<'a> PyStateCollector<'a> {
    fn collect_module_globals(&mut self, suite: &[ast::Stmt]) {
        for stmt in suite {
            match stmt {
                ast::Stmt::Assign(a) => {
                    if let Some(kind_label) = mutable_container_label(&a.value) {
                        for target in &a.targets {
                            if let ast::Expr::Name(n) = target {
                                self.maybe_record_shared(
                                    n.id.as_str(),
                                    n.range().start().to_usize(),
                                    kind_label,
                                );
                            }
                        }
                    }
                }
                ast::Stmt::AnnAssign(a) => {
                    if let Some(val) = &a.value {
                        if let Some(kind_label) = mutable_container_label(val) {
                            if let ast::Expr::Name(n) = a.target.as_ref() {
                                self.maybe_record_shared(
                                    n.id.as_str(),
                                    n.range().start().to_usize(),
                                    kind_label,
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn maybe_record_shared(&mut self, name: &str, byte_pos: usize, container: &str) {
        if name.starts_with("__") || !name.chars().any(|c| c.is_ascii_lowercase()) {
            return;
        }
        self.signals.push(StateSignal {
            kind: StateSignalKind::GlobalShared,
            line: self.index.line_of_byte(byte_pos),
            name: name.to_string(),
            detail: format!("module {container}"),
            count: 0,
        });
    }

    fn walk_suite(&mut self, stmts: &[ast::Stmt]) {
        for stmt in stmts {
            self.walk_stmt(stmt);
        }
    }

    fn walk_stmt(&mut self, stmt: &ast::Stmt) {
        match stmt {
            ast::Stmt::Global(g) => {
                let names: Vec<&str> = g.names.iter().map(|i| i.as_str()).collect();
                let joined = names.join(", ");
                self.signals.push(StateSignal {
                    kind: StateSignalKind::GlobalMutable,
                    line: self.index.line_of_byte(g.range().start().to_usize()),
                    name: joined.clone(),
                    detail: format!("global {joined}"),
                    count: 0,
                });
            }
            ast::Stmt::FunctionDef(f) => {
                for dec in &f.decorator_list {
                    self.walk_expr(dec);
                }
                self.walk_suite(&f.body);
            }
            ast::Stmt::AsyncFunctionDef(f) => {
                for dec in &f.decorator_list {
                    self.walk_expr(dec);
                }
                self.walk_suite(&f.body);
            }
            ast::Stmt::ClassDef(c) => {
                self.check_class_flag_cluster(c);
                for dec in &c.decorator_list {
                    self.walk_expr(dec);
                }
                self.walk_suite(&c.body);
            }
            ast::Stmt::Return(r) => {
                if let Some(v) = &r.value {
                    self.walk_expr(v);
                }
            }
            ast::Stmt::Assign(a) => self.walk_expr(&a.value),
            ast::Stmt::AugAssign(a) => self.walk_expr(&a.value),
            ast::Stmt::AnnAssign(a) => {
                if let Some(v) = &a.value {
                    self.walk_expr(v);
                }
            }
            ast::Stmt::Expr(e) => self.walk_expr(&e.value),
            ast::Stmt::Assert(a) => {
                self.walk_expr(&a.test);
                if let Some(m) = &a.msg {
                    self.walk_expr(m);
                }
            }
            ast::Stmt::Raise(r) => {
                if let Some(e) = &r.exc {
                    self.walk_expr(e);
                }
            }
            ast::Stmt::If(s) => {
                self.walk_expr(&s.test);
                self.walk_suite(&s.body);
                self.walk_suite(&s.orelse);
            }
            ast::Stmt::For(s) => {
                self.walk_expr(&s.iter);
                self.walk_suite(&s.body);
                self.walk_suite(&s.orelse);
            }
            ast::Stmt::AsyncFor(s) => {
                self.walk_expr(&s.iter);
                self.walk_suite(&s.body);
                self.walk_suite(&s.orelse);
            }
            ast::Stmt::While(s) => {
                self.walk_expr(&s.test);
                self.walk_suite(&s.body);
                self.walk_suite(&s.orelse);
            }
            ast::Stmt::With(s) => {
                for item in &s.items {
                    self.walk_expr(&item.context_expr);
                }
                self.walk_suite(&s.body);
            }
            ast::Stmt::AsyncWith(s) => {
                for item in &s.items {
                    self.walk_expr(&item.context_expr);
                }
                self.walk_suite(&s.body);
            }
            ast::Stmt::Try(s) => {
                self.walk_suite(&s.body);
                for h in &s.handlers {
                    let ast::ExceptHandler::ExceptHandler(eh) = h;
                    self.walk_suite(&eh.body);
                }
                self.walk_suite(&s.orelse);
                self.walk_suite(&s.finalbody);
            }
            ast::Stmt::TryStar(s) => {
                self.walk_suite(&s.body);
                for h in &s.handlers {
                    let ast::ExceptHandler::ExceptHandler(eh) = h;
                    self.walk_suite(&eh.body);
                }
                self.walk_suite(&s.orelse);
                self.walk_suite(&s.finalbody);
            }
            ast::Stmt::Match(s) => {
                self.walk_expr(&s.subject);
                for case in &s.cases {
                    if let Some(g) = &case.guard {
                        self.walk_expr(g);
                    }
                    self.walk_suite(&case.body);
                }
            }
            _ => {}
        }
    }

    fn walk_expr(&mut self, expr: &ast::Expr) {
        match expr {
            ast::Expr::Attribute(a) => {
                if let ast::Expr::Name(base) = a.value.as_ref() {
                    let obj = base.id.as_str();
                    let attr = a.attr.as_str();
                    let matched = matches!(
                        (obj, attr),
                        ("datetime", "now" | "utcnow" | "today")
                            | ("date", "today")
                            | ("time", "time" | "monotonic" | "perf_counter")
                            | ("os", "environ" | "getenv")
                    ) || obj == "random";
                    if matched {
                        let label = format!("{obj}.{attr}");
                        self.signals.push(StateSignal {
                            kind: StateSignalKind::EnvClockRandom,
                            line: self.index.line_of_byte(a.range().start().to_usize()),
                            name: label.clone(),
                            detail: label,
                            count: 0,
                        });
                    }
                }
                self.walk_expr(&a.value);
            }
            ast::Expr::Call(c) => {
                self.walk_expr(&c.func);
                for arg in &c.args {
                    self.walk_expr(arg);
                }
                for kw in &c.keywords {
                    self.walk_expr(&kw.value);
                }
            }
            ast::Expr::BinOp(b) => {
                self.walk_expr(&b.left);
                self.walk_expr(&b.right);
            }
            ast::Expr::UnaryOp(u) => self.walk_expr(&u.operand),
            ast::Expr::BoolOp(b) => {
                for v in &b.values {
                    self.walk_expr(v);
                }
            }
            ast::Expr::Compare(c) => {
                self.walk_expr(&c.left);
                for e in &c.comparators {
                    self.walk_expr(e);
                }
            }
            ast::Expr::IfExp(i) => {
                self.walk_expr(&i.test);
                self.walk_expr(&i.body);
                self.walk_expr(&i.orelse);
            }
            ast::Expr::List(l) => l.elts.iter().for_each(|e| self.walk_expr(e)),
            ast::Expr::Tuple(t) => t.elts.iter().for_each(|e| self.walk_expr(e)),
            ast::Expr::Set(s) => s.elts.iter().for_each(|e| self.walk_expr(e)),
            ast::Expr::Dict(d) => {
                for k in d.keys.iter().flatten() {
                    self.walk_expr(k);
                }
                for v in &d.values {
                    self.walk_expr(v);
                }
            }
            ast::Expr::Subscript(s) => {
                self.walk_expr(&s.value);
                self.walk_expr(&s.slice);
            }
            ast::Expr::JoinedStr(j) => j.values.iter().for_each(|e| self.walk_expr(e)),
            ast::Expr::FormattedValue(fv) => self.walk_expr(&fv.value),
            ast::Expr::Await(a) => self.walk_expr(&a.value),
            ast::Expr::NamedExpr(n) => self.walk_expr(&n.value),
            ast::Expr::Lambda(l) => self.walk_expr(&l.body),
            ast::Expr::ListComp(c) => self.walk_expr(&c.elt),
            ast::Expr::SetComp(c) => self.walk_expr(&c.elt),
            ast::Expr::GeneratorExp(c) => self.walk_expr(&c.elt),
            ast::Expr::DictComp(c) => {
                self.walk_expr(&c.key);
                self.walk_expr(&c.value);
            }
            _ => {}
        }
    }

    fn check_class_flag_cluster(&mut self, cls: &ast::StmtClassDef) {
        let mut bool_fields = BTreeSet::new();
        for item in &cls.body {
            match item {
                ast::Stmt::AnnAssign(a) => {
                    if matches!(a.annotation.as_ref(), ast::Expr::Name(ty) if ty.id.as_str() == "bool")
                    {
                        if let ast::Expr::Name(target) = a.target.as_ref() {
                            bool_fields.insert(target.id.to_string());
                        }
                    }
                }
                ast::Stmt::FunctionDef(f) if f.name.as_str() == "__init__" => {
                    collect_init_bool_fields(&f.body, &mut bool_fields);
                }
                _ => {}
            }
        }
        if bool_fields.len() >= FLAG_CLUSTER_THRESHOLD {
            let preview: Vec<&str> = bool_fields.iter().take(6).map(String::as_str).collect();
            self.signals.push(StateSignal {
                kind: StateSignalKind::FlagCluster,
                line: self.index.line_of_byte(cls.range().start().to_usize()),
                name: cls.name.to_string(),
                detail: preview.join(", "),
                count: bool_fields.len(),
            });
        }
    }
}

fn mutable_container_label(expr: &ast::Expr) -> Option<&'static str> {
    match expr {
        ast::Expr::List(_) => Some("list"),
        ast::Expr::Dict(_) => Some("dict"),
        ast::Expr::Set(_) => Some("set"),
        ast::Expr::Call(c) => {
            if let ast::Expr::Name(n) = c.func.as_ref() {
                match n.id.as_str() {
                    "dict" => Some("dict"),
                    "list" => Some("list"),
                    "set" => Some("set"),
                    "defaultdict" => Some("defaultdict"),
                    "Counter" => Some("Counter"),
                    _ => None,
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

fn collect_init_bool_fields(stmts: &[ast::Stmt], out: &mut BTreeSet<String>) {
    for stmt in stmts {
        match stmt {
            ast::Stmt::Assign(a) => {
                if is_bool_constant(&a.value) {
                    for t in &a.targets {
                        if let ast::Expr::Attribute(attr) = t {
                            if matches!(attr.value.as_ref(), ast::Expr::Name(n) if n.id.as_str() == "self")
                            {
                                out.insert(attr.attr.to_string());
                            }
                        }
                    }
                }
            }
            ast::Stmt::AnnAssign(a) => {
                let is_bool = a.value.as_deref().is_some_and(is_bool_constant)
                    || matches!(a.annotation.as_ref(), ast::Expr::Name(ty) if ty.id.as_str() == "bool");
                if is_bool {
                    if let ast::Expr::Attribute(attr) = a.target.as_ref() {
                        if matches!(attr.value.as_ref(), ast::Expr::Name(n) if n.id.as_str() == "self")
                        {
                            out.insert(attr.attr.to_string());
                        }
                    }
                }
            }
            ast::Stmt::If(s) => {
                collect_init_bool_fields(&s.body, out);
                collect_init_bool_fields(&s.orelse, out);
            }
            _ => {}
        }
    }
}

fn is_bool_constant(expr: &ast::Expr) -> bool {
    matches!(
        expr,
        ast::Expr::Constant(c) if matches!(c.value, ast::Constant::Bool(_))
    )
}
