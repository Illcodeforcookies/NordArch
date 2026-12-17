use crate::schema::normalize_ref_idents;
use rustpython_parser::ast;
use std::collections::BTreeSet;

pub(super) fn extract_py_refs(suite: &[ast::Stmt], imports: &BTreeSet<String>) -> Vec<String> {
    let mut collector = PyRefCollector {
        refs: BTreeSet::new(),
    };
    collector.walk_suite(suite);
    for imp in imports {
        if let Some((_, sym)) = imp.split_once("::") {
            if sym != "*" {
                collector.record(sym);
            }
        }
    }
    normalize_ref_idents(collector.refs)
}

struct PyRefCollector {
    refs: BTreeSet<String>,
}

impl PyRefCollector {
    fn record(&mut self, name: &str) {
        if name.len() >= 2
            && !matches!(
                name,
                "self"
                    | "cls"
                    | "None"
                    | "True"
                    | "False"
                    | "int"
                    | "str"
                    | "float"
                    | "bool"
                    | "list"
                    | "dict"
                    | "set"
                    | "tuple"
                    | "Any"
                    | "Optional"
                    | "List"
                    | "Dict"
                    | "Set"
                    | "Tuple"
                    | "Union"
                    | "len"
                    | "print"
                    | "range"
                    | "enumerate"
                    | "isinstance"
            )
        {
            self.refs.insert(name.to_string());
        }
    }

    fn walk_suite(&mut self, stmts: &[ast::Stmt]) {
        for s in stmts {
            self.walk_stmt(s);
        }
    }

    fn walk_stmt(&mut self, stmt: &ast::Stmt) {
        match stmt {
            ast::Stmt::FunctionDef(f) => {
                for dec in &f.decorator_list {
                    self.walk_expr(dec);
                }
                self.walk_arguments(&f.args);
                if let Some(ret) = &f.returns {
                    self.walk_expr(ret);
                }
                self.walk_suite(&f.body);
            }
            ast::Stmt::AsyncFunctionDef(f) => {
                for dec in &f.decorator_list {
                    self.walk_expr(dec);
                }
                self.walk_arguments(&f.args);
                if let Some(ret) = &f.returns {
                    self.walk_expr(ret);
                }
                self.walk_suite(&f.body);
            }
            ast::Stmt::ClassDef(c) => {
                for dec in &c.decorator_list {
                    self.walk_expr(dec);
                }
                for base in &c.bases {
                    self.walk_expr(base);
                }
                for kw in &c.keywords {
                    self.walk_expr(&kw.value);
                }
                self.walk_suite(&c.body);
            }
            ast::Stmt::Return(r) => {
                if let Some(v) = &r.value {
                    self.walk_expr(v);
                }
            }
            ast::Stmt::Assign(a) => {
                for t in &a.targets {
                    self.walk_expr(t);
                }
                self.walk_expr(&a.value);
            }
            ast::Stmt::AugAssign(a) => {
                self.walk_expr(&a.target);
                self.walk_expr(&a.value);
            }
            ast::Stmt::AnnAssign(a) => {
                self.walk_expr(&a.target);
                self.walk_expr(&a.annotation);
                if let Some(v) = &a.value {
                    self.walk_expr(v);
                }
            }
            ast::Stmt::TypeAlias(ta) => self.walk_expr(&ta.value),
            ast::Stmt::Expr(e) => self.walk_expr(&e.value),
            ast::Stmt::Raise(r) => {
                if let Some(exc) = &r.exc {
                    self.walk_expr(exc);
                }
                if let Some(cause) = &r.cause {
                    self.walk_expr(cause);
                }
            }
            ast::Stmt::Assert(a) => {
                self.walk_expr(&a.test);
                if let Some(msg) = &a.msg {
                    self.walk_expr(msg);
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
                    if let Some(ty) = &eh.type_ {
                        self.walk_expr(ty);
                    }
                    self.walk_suite(&eh.body);
                }
                self.walk_suite(&s.orelse);
                self.walk_suite(&s.finalbody);
            }
            ast::Stmt::TryStar(s) => {
                self.walk_suite(&s.body);
                for h in &s.handlers {
                    let ast::ExceptHandler::ExceptHandler(eh) = h;
                    if let Some(ty) = &eh.type_ {
                        self.walk_expr(ty);
                    }
                    self.walk_suite(&eh.body);
                }
                self.walk_suite(&s.orelse);
                self.walk_suite(&s.finalbody);
            }
            ast::Stmt::Match(s) => {
                self.walk_expr(&s.subject);
                for c in &s.cases {
                    if let Some(g) = &c.guard {
                        self.walk_expr(g);
                    }
                    self.walk_suite(&c.body);
                }
            }
            _ => {}
        }
    }

    fn walk_arguments(&mut self, args: &ast::Arguments) {
        for a in args
            .posonlyargs
            .iter()
            .chain(args.args.iter())
            .chain(args.kwonlyargs.iter())
        {
            if let Some(ann) = &a.def.annotation {
                self.walk_expr(ann);
            }
            if let Some(def) = &a.default {
                self.walk_expr(def);
            }
        }
        if let Some(va) = &args.vararg {
            if let Some(ann) = &va.annotation {
                self.walk_expr(ann);
            }
        }
        if let Some(ka) = &args.kwarg {
            if let Some(ann) = &ka.annotation {
                self.walk_expr(ann);
            }
        }
    }

    fn walk_expr(&mut self, expr: &ast::Expr) {
        match expr {
            ast::Expr::Name(n) => {
                if matches!(n.ctx, ast::ExprContext::Load) {
                    self.record(n.id.as_str());
                }
            }
            ast::Expr::Attribute(a) => {
                self.record(a.attr.as_str());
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
            ast::Expr::Subscript(s) => {
                self.walk_expr(&s.value);
                self.walk_expr(&s.slice);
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
            ast::Expr::BinOp(b) => {
                self.walk_expr(&b.left);
                self.walk_expr(&b.right);
            }
            ast::Expr::UnaryOp(u) => self.walk_expr(&u.operand),
            ast::Expr::BoolOp(b) => b.values.iter().for_each(|v| self.walk_expr(v)),
            ast::Expr::Compare(c) => {
                self.walk_expr(&c.left);
                c.comparators.iter().for_each(|v| self.walk_expr(v));
            }
            ast::Expr::IfExp(i) => {
                self.walk_expr(&i.test);
                self.walk_expr(&i.body);
                self.walk_expr(&i.orelse);
            }
            ast::Expr::Await(a) => self.walk_expr(&a.value),
            ast::Expr::Yield(y) => {
                if let Some(v) = &y.value {
                    self.walk_expr(v);
                }
            }
            ast::Expr::YieldFrom(y) => self.walk_expr(&y.value),
            ast::Expr::Lambda(l) => {
                self.walk_arguments(&l.args);
                self.walk_expr(&l.body);
            }
            ast::Expr::NamedExpr(n) => {
                self.walk_expr(&n.target);
                self.walk_expr(&n.value);
            }
            ast::Expr::Starred(s) => self.walk_expr(&s.value),
            ast::Expr::JoinedStr(j) => j.values.iter().for_each(|v| self.walk_expr(v)),
            ast::Expr::FormattedValue(f) => self.walk_expr(&f.value),
            ast::Expr::ListComp(c) => {
                self.walk_expr(&c.elt);
                self.walk_comps(&c.generators);
            }
            ast::Expr::SetComp(c) => {
                self.walk_expr(&c.elt);
                self.walk_comps(&c.generators);
            }
            ast::Expr::GeneratorExp(c) => {
                self.walk_expr(&c.elt);
                self.walk_comps(&c.generators);
            }
            ast::Expr::DictComp(c) => {
                self.walk_expr(&c.key);
                self.walk_expr(&c.value);
                self.walk_comps(&c.generators);
            }
            ast::Expr::Slice(s) => {
                if let Some(v) = &s.lower {
                    self.walk_expr(v);
                }
                if let Some(v) = &s.upper {
                    self.walk_expr(v);
                }
                if let Some(v) = &s.step {
                    self.walk_expr(v);
                }
            }
            _ => {}
        }
    }

    fn walk_comps(&mut self, gens: &[ast::Comprehension]) {
        for g in gens {
            self.walk_expr(&g.iter);
            for cond in &g.ifs {
                self.walk_expr(cond);
            }
        }
    }
}
