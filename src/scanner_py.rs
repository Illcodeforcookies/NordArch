#[path = "scanner_py_contracts.rs"]
mod scanner_py_contracts;
#[path = "scanner_py_dupes.rs"]
mod scanner_py_dupes;
#[path = "scanner_py_pep701.rs"]
mod scanner_py_pep701;
#[path = "scanner_py_refs.rs"]
mod scanner_py_refs;
#[path = "scanner_py_state.rs"]
mod scanner_py_state;

use crate::schema::{normalize_rel_path, strip_utf8_bom, ReexportRef, ScanError, ScanResult};
use rustpython_parser::{ast, Parse};
use std::collections::{BTreeMap, BTreeSet};

pub fn scan_python_source(rel_path: &str, source: &str) -> Result<ScanResult, ScanError> {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(source);
    let (suite, rewritten) = match ast::Suite::parse(clean, &norm_path) {
        Ok(s) => (s, None),
        Err(orig_err) => {
            let err_msg = orig_err.to_string();
            let fallback = err_msg
                .contains("f-string")
                .then(|| scanner_py_pep701::normalize_pep701_fstrings(clean))
                .flatten();
            if let Some(norm_src) = fallback {
                match ast::Suite::parse(&norm_src, &norm_path) {
                    Ok(s) => (s, Some(norm_src)),
                    Err(_) => {
                        return Err(ScanError::new(
                            &norm_path,
                            format!("Ogiltig Python-syntax: {err_msg}"),
                        ));
                    }
                }
            } else {
                return Err(ScanError::new(
                    &norm_path,
                    format!("Ogiltig Python-syntax: {err_msg}"),
                ));
            }
        }
    };
    let parsed_source = rewritten.as_deref().unwrap_or(clean);

    let is_init_py = norm_path == "__init__.py" || norm_path.ends_with("/__init__.py");
    let mut ctx = PyCollector {
        is_init_py,
        imports: BTreeSet::new(),
        symbols: BTreeSet::new(),
        dunder_all: None,
        top_bindings: BTreeMap::new(),
        explicit_reexports: BTreeSet::new(),
        init_wildcards: BTreeSet::new(),
    };
    ctx.walk_suite(&suite, true);

    let reexports = ctx.finish_reexports();
    let contracts =
        scanner_py_contracts::extract_py_contracts(parsed_source, &suite, ctx.dunder_all.as_ref());
    let functions = scanner_py_dupes::extract_py_functions(parsed_source, &suite);
    let refs = scanner_py_refs::extract_py_refs(&suite, &ctx.imports);
    let state_signals = scanner_py_state::extract_py_state_signals(parsed_source, &suite);
    Ok(ScanResult {
        path: norm_path,
        language: "python".to_string(),
        imports: ctx.imports.into_iter().collect(),
        reexports: reexports.into_iter().collect(),
        modules: Vec::new(),
        symbols: ctx.symbols.into_iter().collect(),
        contracts,
        functions,
        refs,
        state_signals,
        ignored_test_items: 0,
    })
}

struct PyCollector {
    is_init_py: bool,
    imports: BTreeSet<String>,
    symbols: BTreeSet<String>,
    dunder_all: Option<BTreeSet<String>>,
    // Flera `import a.b` / `import a.c` delar samma rotbindning `a` — lagra alla källor.
    top_bindings: BTreeMap<String, Vec<(String, Option<String>)>>,
    explicit_reexports: BTreeSet<ReexportRef>,
    init_wildcards: BTreeSet<ReexportRef>,
}

impl PyCollector {
    fn record_symbol(&mut self, name: &str) {
        if name != "_" && !name.is_empty() {
            self.symbols.insert(name.to_string());
        }
    }

    fn walk_suite(&mut self, stmts: &[ast::Stmt], module_scope: bool) {
        for stmt in stmts {
            self.walk_stmt(stmt, module_scope);
        }
    }

    fn walk_stmt(&mut self, stmt: &ast::Stmt, module_scope: bool) {
        match stmt {
            ast::Stmt::Import(imp) => self.handle_import(imp, module_scope),
            ast::Stmt::ImportFrom(imp) => self.handle_import_from(imp, module_scope),
            ast::Stmt::FunctionDef(f) => {
                if module_scope {
                    self.record_symbol(f.name.as_str());
                }
                self.walk_suite(&f.body, false);
            }
            ast::Stmt::AsyncFunctionDef(f) => {
                if module_scope {
                    self.record_symbol(f.name.as_str());
                }
                self.walk_suite(&f.body, false);
            }
            ast::Stmt::ClassDef(c) => {
                if module_scope {
                    self.record_symbol(c.name.as_str());
                }
                self.walk_suite(&c.body, false);
            }
            ast::Stmt::TypeAlias(ta) => {
                if module_scope {
                    if let ast::Expr::Name(name) = ta.name.as_ref() {
                        self.record_symbol(name.id.as_str());
                    }
                }
            }
            ast::Stmt::Assign(a) => {
                if module_scope {
                    for target in &a.targets {
                        if let ast::Expr::Name(name) = target {
                            let id = name.id.as_str();
                            if id == "__all__" {
                                let set = self.dunder_all.get_or_insert_with(BTreeSet::new);
                                collect_string_sequence(&a.value, set);
                            } else {
                                self.record_symbol(id);
                            }
                        }
                    }
                }
            }
            ast::Stmt::AnnAssign(a) => {
                if module_scope {
                    if let ast::Expr::Name(name) = a.target.as_ref() {
                        let id = name.id.as_str();
                        if id == "__all__" {
                            if let Some(val) = &a.value {
                                let set = self.dunder_all.get_or_insert_with(BTreeSet::new);
                                collect_string_sequence(val, set);
                            }
                        } else {
                            self.record_symbol(id);
                        }
                    }
                }
            }
            ast::Stmt::AugAssign(a) => {
                if module_scope {
                    if let ast::Expr::Name(name) = a.target.as_ref() {
                        if name.id.as_str() == "__all__" {
                            let set = self.dunder_all.get_or_insert_with(BTreeSet::new);
                            collect_string_sequence(&a.value, set);
                        }
                    }
                }
            }
            ast::Stmt::Expr(e) => {
                if module_scope {
                    self.try_collect_dunder_all_call(&e.value);
                }
            }
            ast::Stmt::If(s) => {
                self.walk_suite(&s.body, module_scope);
                self.walk_suite(&s.orelse, module_scope);
            }
            ast::Stmt::Try(s) => {
                self.walk_suite(&s.body, module_scope);
                for h in &s.handlers {
                    let ast::ExceptHandler::ExceptHandler(eh) = h;
                    self.walk_suite(&eh.body, module_scope);
                }
                self.walk_suite(&s.orelse, module_scope);
                self.walk_suite(&s.finalbody, module_scope);
            }
            ast::Stmt::TryStar(s) => {
                self.walk_suite(&s.body, module_scope);
                for h in &s.handlers {
                    let ast::ExceptHandler::ExceptHandler(eh) = h;
                    self.walk_suite(&eh.body, module_scope);
                }
                self.walk_suite(&s.orelse, module_scope);
                self.walk_suite(&s.finalbody, module_scope);
            }
            ast::Stmt::With(s) => self.walk_suite(&s.body, module_scope),
            ast::Stmt::AsyncWith(s) => self.walk_suite(&s.body, module_scope),
            ast::Stmt::For(s) => {
                self.walk_suite(&s.body, false);
                self.walk_suite(&s.orelse, false);
            }
            ast::Stmt::AsyncFor(s) => {
                self.walk_suite(&s.body, false);
                self.walk_suite(&s.orelse, false);
            }
            ast::Stmt::While(s) => {
                self.walk_suite(&s.body, false);
                self.walk_suite(&s.orelse, false);
            }
            ast::Stmt::Match(s) => {
                for case in &s.cases {
                    self.walk_suite(&case.body, module_scope);
                }
            }
            _ => {}
        }
    }

    fn handle_import(&mut self, imp: &ast::StmtImport, module_scope: bool) {
        for alias in &imp.names {
            let mod_name = alias.name.as_str();
            if mod_name == "__future__" {
                continue;
            }
            self.imports.insert(mod_name.to_string());
            if module_scope {
                let local = alias
                    .asname
                    .as_deref()
                    .unwrap_or_else(|| mod_name.split('.').next().unwrap_or(mod_name));
                self.top_bindings
                    .entry(local.to_string())
                    .or_default()
                    .push((mod_name.to_string(), None));
                if alias.asname.as_deref() == Some(mod_name) {
                    self.explicit_reexports.insert(ReexportRef {
                        source: mod_name.to_string(),
                        symbol: None,
                        alias: None,
                    });
                }
            }
        }
    }

    fn handle_import_from(&mut self, imp: &ast::StmtImportFrom, module_scope: bool) {
        let level = imp.level.map(|l| l.to_usize()).unwrap_or(0);
        let mod_part = imp.module.as_deref().unwrap_or("");
        if level == 0 && mod_part == "__future__" {
            return;
        }
        let source_mod = if level > 0 {
            format!("{}{}", ".".repeat(level), mod_part)
        } else {
            mod_part.to_string()
        };

        for alias in &imp.names {
            let sym = alias.name.as_str();
            self.imports.insert(format!("{source_mod}::{sym}"));
            if !module_scope {
                continue;
            }
            if sym == "*" {
                if self.is_init_py {
                    self.init_wildcards.insert(ReexportRef {
                        source: source_mod.clone(),
                        symbol: Some("*".to_string()),
                        alias: None,
                    });
                }
                continue;
            }
            let local = alias.asname.as_deref().unwrap_or(sym);
            self.top_bindings
                .entry(local.to_string())
                .or_default()
                .push((source_mod.clone(), Some(sym.to_string())));
            if alias.asname.as_deref() == Some(sym) {
                self.explicit_reexports.insert(ReexportRef {
                    source: source_mod.clone(),
                    symbol: Some(sym.to_string()),
                    alias: None,
                });
            }
        }
    }

    fn try_collect_dunder_all_call(&mut self, expr: &ast::Expr) {
        let ast::Expr::Call(call) = expr else {
            return;
        };
        let ast::Expr::Attribute(attr) = call.func.as_ref() else {
            return;
        };
        let ast::Expr::Name(target) = attr.value.as_ref() else {
            return;
        };
        if target.id.as_str() != "__all__" {
            return;
        }
        let method = attr.attr.as_str();
        if method == "append" {
            if let Some(first) = call.args.first() {
                if let Some(s) = extract_str_constant(first) {
                    self.dunder_all
                        .get_or_insert_with(BTreeSet::new)
                        .insert(s.to_string());
                }
            }
        } else if method == "extend" {
            if let Some(first) = call.args.first() {
                let set = self.dunder_all.get_or_insert_with(BTreeSet::new);
                collect_string_sequence(first, set);
            }
        }
    }

    fn finish_reexports(&self) -> BTreeSet<ReexportRef> {
        let mut out = self.explicit_reexports.clone();
        if let Some(all_names) = &self.dunder_all {
            for name in all_names {
                if let Some(entries) = self.top_bindings.get(name) {
                    for (source, sym_opt) in entries {
                        out.insert(build_reexport(source, sym_opt.as_deref(), name));
                    }
                }
            }
        } else if self.is_init_py {
            out.extend(self.init_wildcards.iter().cloned());
            for (local, entries) in &self.top_bindings {
                if local.starts_with('_') {
                    continue;
                }
                for (source, sym_opt) in entries {
                    out.insert(build_reexport(source, sym_opt.as_deref(), local));
                }
            }
        }
        out
    }
}

fn build_reexport(source: &str, sym_opt: Option<&str>, local: &str) -> ReexportRef {
    let alias = match sym_opt {
        Some(orig) if orig == local => None,
        None if source == local => None,
        _ => Some(local.to_string()),
    };
    ReexportRef {
        source: source.to_string(),
        symbol: sym_opt.map(|s| s.to_string()),
        alias,
    }
}

fn extract_str_constant(expr: &ast::Expr) -> Option<&str> {
    if let ast::Expr::Constant(c) = expr {
        if let ast::Constant::Str(s) = &c.value {
            return Some(s.as_str());
        }
    }
    None
}

fn collect_string_sequence(expr: &ast::Expr, out: &mut BTreeSet<String>) {
    match expr {
        ast::Expr::List(l) => {
            for elt in &l.elts {
                if let Some(s) = extract_str_constant(elt) {
                    out.insert(s.to_string());
                }
            }
        }
        ast::Expr::Tuple(t) => {
            for elt in &t.elts {
                if let Some(s) = extract_str_constant(elt) {
                    out.insert(s.to_string());
                }
            }
        }
        ast::Expr::BinOp(b) if matches!(b.op, ast::Operator::Add) => {
            collect_string_sequence(&b.left, out);
            collect_string_sequence(&b.right, out);
        }
        _ => {}
    }
}
