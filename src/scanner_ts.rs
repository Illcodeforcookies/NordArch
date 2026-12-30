#[path = "scanner_ts_contracts.rs"]
mod scanner_ts_contracts;
#[path = "scanner_ts_dupes.rs"]
mod scanner_ts_dupes;
#[path = "scanner_ts_state.rs"]
mod scanner_ts_state;

use crate::schema::{
    normalize_ref_idents, normalize_rel_path, strip_utf8_bom, ReexportRef, ScanError, ScanResult,
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    ImportDeclarationSpecifier, ModuleExportName, ObjectPropertyKind, Program, PropertyKey,
    Statement, TSModuleReference,
};
use oxc_ast_visit::{walk, Visit};
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::collections::{BTreeMap, BTreeSet};

pub fn scan_ts_source(rel_path: &str, source: &str) -> Result<ScanResult, ScanError> {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(source);
    let source_type = SourceType::from_path(&norm_path).map_err(|_| {
        ScanError::new(&norm_path, "Okänd TypeScript/JavaScript-filändelse.")
    })?;
    let lang = if source_type.is_javascript() {
        "javascript"
    } else {
        "typescript"
    };

    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, clean, source_type).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        let detail = parsed
            .diagnostics
            .first()
            .map(|e| e.to_string())
            .unwrap_or_else(|| "Syntaxfel i TS/JS".to_string());
        return Err(ScanError::new(
            &norm_path,
            format!("Ogiltig {lang}-syntax: {detail}"),
        ));
    }

    let mut collector = TsCollector::default();
    collector.collect_program(&parsed.program);
    collector.visit_program(&parsed.program);

    let contracts = scanner_ts_contracts::extract_ts_contracts(clean, &parsed.program);
    let functions = scanner_ts_dupes::extract_ts_functions(clean, &parsed.program);
    let state_signals = scanner_ts_state::extract_ts_state_signals(clean, &parsed.program);
    let refs = normalize_ref_idents(collector.refs);
    Ok(ScanResult {
        path: norm_path,
        language: lang.to_string(),
        imports: collector.imports.into_iter().collect(),
        reexports: collector.reexports.into_iter().collect(),
        modules: Vec::new(),
        symbols: collector.symbols.into_iter().collect(),
        contracts,
        functions,
        refs,
        state_signals,
        ignored_test_items: 0,
    })
}

#[derive(Default)]
struct TsCollector {
    imports: BTreeSet<String>,
    reexports: BTreeSet<ReexportRef>,
    symbols: BTreeSet<String>,
    refs: BTreeSet<String>,
    // Sparar `local -> (source, imported_sym)` för 2-stegs `import { a }; export { a };`
    import_bindings: BTreeMap<String, (String, Option<String>)>,
}

impl TsCollector {
    fn record_symbol(&mut self, name: &str) {
        if !name.is_empty() && name != "_" {
            self.symbols.insert(name.to_string());
        }
    }

    fn collect_program<'a>(&mut self, program: &Program<'a>) {
        for stmt in &program.body {
            match stmt {
                Statement::ImportDeclaration(imp) => {
                    let source = imp.source.value.as_str().unwrap_or_default().to_string();
                    match &imp.specifiers {
                        None => {
                            self.imports.insert(source);
                        }
                        Some(specs) if specs.is_empty() => {
                            self.imports.insert(source);
                        }
                        Some(specs) => {
                            for spec in specs {
                                match spec {
                                    ImportDeclarationSpecifier::ImportSpecifier(s) => {
                                        let imported = module_export_name(&s.imported);
                                        let local = s.local.name.as_str().to_string();
                                        self.refs.insert(imported.clone());
                                        self.refs.insert(local.clone());
                                        self.imports.insert(format!("{source}::{imported}"));
                                        self.import_bindings
                                            .insert(local, (source.clone(), Some(imported)));
                                    }
                                    ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                                        let local = s.local.name.as_str().to_string();
                                        self.imports.insert(format!("{source}::default"));
                                        self.import_bindings.insert(
                                            local,
                                            (source.clone(), Some("default".to_string())),
                                        );
                                    }
                                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                                        let local = s.local.name.as_str().to_string();
                                        self.imports.insert(source.clone());
                                        self.import_bindings.insert(local, (source.clone(), None));
                                    }
                                }
                            }
                        }
                    }
                }
                Statement::TSImportEqualsDeclaration(ie) => {
                    if let TSModuleReference::ExternalModuleReference(ext) = &ie.module_reference {
                        let source = ext.expression.value.as_str().unwrap_or_default().to_string();
                        self.imports.insert(source.clone());
                        let local = ie.id.name.as_str().to_string();
                        self.import_bindings.insert(local, (source, None));
                    }
                }
                Statement::ExportDeclaration(exp) => {
                    self.collect_declaration(&exp.declaration);
                }
                Statement::ExportNamedDeclaration(exp) => {
                    for spec in &exp.specifiers {
                        let local = module_export_name(&spec.local);
                        let exported = module_export_name(&spec.exported);
                        self.refs.insert(local.clone());
                        self.refs.insert(exported.clone());
                        if let Some((source, orig_sym)) = self.import_bindings.get(&local) {
                            let alias = match orig_sym.as_deref() {
                                Some(orig) if orig == exported => None,
                                None if local == exported => None,
                                _ => Some(exported.clone()),
                            };
                            self.reexports.insert(ReexportRef {
                                source: source.clone(),
                                symbol: orig_sym.clone(),
                                alias,
                            });
                        } else {
                            self.record_symbol(&exported);
                        }
                    }
                }
                Statement::ExportFromDeclaration(exp) => {
                    let source = exp.source.value.as_str().unwrap_or_default().to_string();
                    for spec in &exp.specifiers {
                        let local = module_export_name(&spec.local);
                        let exported = module_export_name(&spec.exported);
                        self.refs.insert(local.clone());
                        self.refs.insert(exported.clone());
                        let alias = (exported != local).then_some(exported);
                        self.reexports.insert(ReexportRef {
                            source: source.clone(),
                            symbol: Some(local),
                            alias,
                        });
                    }
                }
                Statement::ExportAllDeclaration(exp) => {
                    let source = exp.source.value.as_str().unwrap_or_default().to_string();
                    let alias = exp.exported.as_ref().map(module_export_name);
                    self.reexports.insert(ReexportRef {
                        source,
                        symbol: Some("*".to_string()),
                        alias,
                    });
                }
                Statement::ExportDefaultDeclaration(exp) => {
                    let is_reexport = matches!(
                        &exp.declaration,
                        ExportDefaultDeclarationKind::Identifier(id)
                            if self.import_bindings.contains_key(id.name.as_str())
                    );
                    if !is_reexport {
                        self.record_symbol("default");
                    }
                    match &exp.declaration {
                        ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                            if let Some(id) = &f.id {
                                self.record_symbol(id.name.as_str());
                            }
                        }
                        ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                            if let Some(id) = &c.id {
                                self.record_symbol(id.name.as_str());
                            }
                        }
                        ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) => {
                            self.record_symbol(i.id.name.as_str());
                        }
                        ExportDefaultDeclarationKind::Identifier(id) => {
                            let name = id.name.as_str();
                            if let Some((source, orig_sym)) = self.import_bindings.get(name) {
                                self.reexports.insert(ReexportRef {
                                    source: source.clone(),
                                    symbol: orig_sym.clone(),
                                    alias: Some("default".to_string()),
                                });
                            }
                        }
                        _ => {}
                    }
                }
                Statement::VariableDeclaration(v) => self.collect_var_decl(v),
                Statement::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        self.record_symbol(id.name.as_str());
                    }
                }
                Statement::ClassDeclaration(c) => {
                    if let Some(id) = &c.id {
                        self.record_symbol(id.name.as_str());
                    }
                }
                Statement::TSTypeAliasDeclaration(t) => self.record_symbol(t.id.name.as_str()),
                Statement::TSInterfaceDeclaration(i) => self.record_symbol(i.id.name.as_str()),
                Statement::TSEnumDeclaration(e) => self.record_symbol(e.id.name.as_str()),
                Statement::TSNamespaceDeclaration(n) => self.record_symbol(n.id.name.as_str()),
                _ => {}
            }
        }
    }

    fn collect_declaration<'a>(&mut self, decl: &Declaration<'a>) {
        match decl {
            Declaration::VariableDeclaration(v) => self.collect_var_decl(v),
            Declaration::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    self.record_symbol(id.name.as_str());
                }
            }
            Declaration::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    self.record_symbol(id.name.as_str());
                }
            }
            Declaration::TSTypeAliasDeclaration(t) => self.record_symbol(t.id.name.as_str()),
            Declaration::TSInterfaceDeclaration(i) => self.record_symbol(i.id.name.as_str()),
            Declaration::TSEnumDeclaration(e) => self.record_symbol(e.id.name.as_str()),
            Declaration::TSNamespaceDeclaration(n) => self.record_symbol(n.id.name.as_str()),
            Declaration::TSImportEqualsDeclaration(ie) => self.record_symbol(ie.id.name.as_str()),
            _ => {}
        }
    }

    fn collect_var_decl<'a>(&mut self, v: &oxc_ast::ast::VariableDeclaration<'a>) {
        for decl in &v.declarations {
            self.collect_binding_pattern(&decl.id);
        }
    }

    fn collect_binding_pattern<'a>(&mut self, pat: &BindingPattern<'a>) {
        match pat {
            BindingPattern::BindingIdentifier(id) => self.record_symbol(id.name.as_str()),
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    self.collect_binding_pattern(&prop.value);
                }
                if let Some(rest) = &obj.rest {
                    self.collect_binding_pattern(&rest.argument);
                }
            }
            BindingPattern::ArrayPattern(arr) => {
                for elem in &arr.elements {
                    if let Some(bp) = elem.as_binding_pattern() {
                        self.collect_binding_pattern(bp);
                    }
                }
                if let Some(rest) = &arr.rest {
                    self.collect_binding_pattern(&rest.argument);
                }
            }
            BindingPattern::AssignmentPattern(ap) => {
                self.collect_binding_pattern(&ap.left);
            }
        }
    }

    fn collect_cjs_export(&mut self, assign: &oxc_ast::ast::AssignmentExpression<'_>) {
        let AssignmentTarget::StaticMemberExpression(mem) = &assign.left else {
            return;
        };
        let is_exports_prop =
            matches!(&mem.object, Expression::Identifier(id) if id.name == "exports");
        if is_exports_prop {
            self.record_symbol(mem.property.name.as_str());
            return;
        }
        let is_module_exports = mem.property.name == "exports"
            && matches!(&mem.object, Expression::Identifier(id) if id.name == "module");
        if is_module_exports {
            if let Expression::ObjectExpression(obj) = &assign.right {
                for prop in &obj.properties {
                    if let ObjectPropertyKind::ObjectProperty(p) = prop {
                        if let Some(name) = property_key_name(&p.key) {
                            self.record_symbol(&name);
                        }
                    }
                }
            }
        }
    }
}

impl<'a> Visit<'a> for TsCollector {
    fn visit_call_expression(&mut self, it: &oxc_ast::ast::CallExpression<'a>) {
        if !it.optional && it.arguments.len() == 1 {
            if let Expression::Identifier(id) = &it.callee {
                if id.name == "require" {
                    if let Some(spec) = it.arguments[0]
                        .as_expression()
                        .and_then(extract_string_literal)
                    {
                        self.imports.insert(spec.to_string());
                    }
                }
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_import_expression(&mut self, it: &oxc_ast::ast::ImportExpression<'a>) {
        if let Some(spec) = extract_string_literal(&it.source) {
            self.imports.insert(spec.to_string());
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_assignment_expression(&mut self, it: &oxc_ast::ast::AssignmentExpression<'a>) {
        self.collect_cjs_export(it);
        walk::walk_assignment_expression(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &oxc_ast::ast::IdentifierReference<'a>) {
        let name = it.name.as_str();
        if name.len() >= 2 && !matches!(name, "undefined" | "console" | "window" | "document" | "Promise" | "Array" | "Object" | "String" | "Number" | "Boolean" | "Math" | "JSON" | "Error") {
            self.refs.insert(name.to_string());
        }
    }

    fn visit_static_member_expression(&mut self, it: &oxc_ast::ast::StaticMemberExpression<'a>) {
        let prop = it.property.name.as_str();
        if prop.len() >= 2 {
            self.refs.insert(prop.to_string());
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_ts_type_reference(&mut self, it: &oxc_ast::ast::TSTypeReference<'a>) {
        collect_ts_type_name(&it.type_name, &mut self.refs);
        walk::walk_ts_type_reference(self, it);
    }
}

fn collect_ts_type_name(name: &oxc_ast::ast::TSTypeName<'_>, out: &mut BTreeSet<String>) {
    match name {
        oxc_ast::ast::TSTypeName::IdentifierReference(id) => {
            out.insert(id.name.as_str().to_string());
        }
        oxc_ast::ast::TSTypeName::QualifiedName(q) => {
            collect_ts_type_name(&q.left, out);
            out.insert(q.right.name.as_str().to_string());
        }
        oxc_ast::ast::TSTypeName::ThisExpression(_) => {}
    }
}

fn module_export_name(name: &ModuleExportName<'_>) -> String {
    match name {
        ModuleExportName::IdentifierName(n) => n.name.as_str().to_string(),
        ModuleExportName::IdentifierReference(n) => n.name.as_str().to_string(),
        ModuleExportName::StringLiteral(s) => s.value.as_str().unwrap_or_default().to_string(),
    }
}

fn extract_string_literal<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match expr {
        Expression::StringLiteral(s) => s.value.as_str(),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() && t.quasis.len() == 1 => {
            t.quasis[0].value.cooked.as_ref().and_then(|s| s.as_str())
        }
        _ => None,
    }
}

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.as_str().to_string()),
        PropertyKey::StringLiteral(s) => s.value.as_str().map(str::to_string),
        _ => None,
    }
}
