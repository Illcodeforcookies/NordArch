use crate::schema::{LineIndex, StateSignal, StateSignalKind};
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, ClassElement, Declaration, Expression,
    ObjectPropertyKind, Program, PropertyKey, Statement, TSSignature, TSType,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

const FLAG_CLUSTER_THRESHOLD: usize = 4;

pub(super) fn extract_ts_state_signals(source: &str, program: &Program<'_>) -> Vec<StateSignal> {
    let index = LineIndex::from_source(source);
    let mut collector = TsStateCollector {
        index: &index,
        signals: Vec::new(),
    };
    collector.collect_top_level(program);
    collector.visit_program(program);
    collector.signals.sort();
    collector.signals.dedup();
    collector.signals
}

struct TsStateCollector<'a> {
    index: &'a LineIndex<'a>,
    signals: Vec<StateSignal>,
}

impl<'a> TsStateCollector<'a> {
    fn collect_top_level(&mut self, program: &Program<'_>) {
        for stmt in &program.body {
            match stmt {
                Statement::VariableDeclaration(var_decl) => {
                    self.inspect_top_var_decl(var_decl);
                }
                Statement::ExportDeclaration(exp) => {
                    if let Declaration::VariableDeclaration(var_decl) = &exp.declaration {
                        self.inspect_top_var_decl(var_decl);
                    }
                }
                _ => {}
            }
        }
    }

    fn inspect_top_var_decl(&mut self, var_decl: &VariableDeclaration<'_>) {
        let is_mut = matches!(
            var_decl.kind,
            VariableDeclarationKind::Let | VariableDeclarationKind::Var
        );
        let kw = match var_decl.kind {
            VariableDeclarationKind::Let => "let",
            VariableDeclarationKind::Var => "var",
            _ => "const",
        };
        for decl in &var_decl.declarations {
            let Some(name) = binding_ident_name(&decl.id) else {
                continue;
            };
            let line = self.index.line_of_byte(decl.span.start as usize);
            if is_mut {
                self.signals.push(StateSignal {
                    kind: StateSignalKind::GlobalMutable,
                    line,
                    name: name.to_string(),
                    detail: format!("module {kw}"),
                    count: 0,
                });
            } else if let Some(init) = &decl.init {
                if let Some(ctor) = shared_collection_ctor(init) {
                    self.signals.push(StateSignal {
                        kind: StateSignalKind::GlobalShared,
                        line,
                        name: name.to_string(),
                        detail: format!("const new {ctor}"),
                        count: 0,
                    });
                }
            }
            if let Some(Expression::ObjectExpression(obj)) = &decl.init {
                self.check_object_bool_cluster(name, line, obj);
            }
        }
    }

    fn check_object_bool_cluster(
        &mut self,
        name: &str,
        line: usize,
        obj: &oxc_ast::ast::ObjectExpression<'_>,
    ) {
        let mut bool_keys = BTreeSet::new();
        for prop in &obj.properties {
            if let ObjectPropertyKind::ObjectProperty(p) = prop {
                if matches!(p.value, Expression::BooleanLiteral(_)) {
                    if let Some(key) = prop_key_name(&p.key) {
                        bool_keys.insert(key);
                    }
                }
            }
        }
        if bool_keys.len() >= FLAG_CLUSTER_THRESHOLD {
            let preview: Vec<&str> = bool_keys.iter().take(6).map(String::as_str).collect();
            self.signals.push(StateSignal {
                kind: StateSignalKind::FlagCluster,
                line,
                name: name.to_string(),
                detail: preview.join(", "),
                count: bool_keys.len(),
            });
        }
    }
}

impl<'a, 'b> Visit<'b> for TsStateCollector<'a> {
    fn visit_assignment_expression(&mut self, expr: &oxc_ast::ast::AssignmentExpression<'b>) {
        if let AssignmentTarget::StaticMemberExpression(mem) = &expr.left {
            if let Expression::Identifier(id) = &mem.object {
                let obj = id.name.as_str();
                if matches!(obj, "globalThis" | "window") {
                    let prop = mem.property.name.as_str();
                    let label = format!("{obj}.{prop}");
                    self.signals.push(StateSignal {
                        kind: StateSignalKind::GlobalMutable,
                        line: self.index.line_of_byte(expr.span.start as usize),
                        name: label.clone(),
                        detail: label,
                        count: 0,
                    });
                }
            }
        }
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_new_expression(&mut self, expr: &oxc_ast::ast::NewExpression<'b>) {
        if expr.arguments.is_empty() {
            if let Expression::Identifier(id) = &expr.callee {
                if id.name == "Date" {
                    self.signals.push(StateSignal {
                        kind: StateSignalKind::EnvClockRandom,
                        line: self.index.line_of_byte(expr.span.start as usize),
                        name: "new Date()".to_string(),
                        detail: "new Date()".to_string(),
                        count: 0,
                    });
                }
            }
        }
        walk::walk_new_expression(self, expr);
    }

    fn visit_static_member_expression(
        &mut self,
        expr: &oxc_ast::ast::StaticMemberExpression<'b>,
    ) {
        if let Expression::Identifier(id) = &expr.object {
            let obj = id.name.as_str();
            let prop = expr.property.name.as_str();
            let matched = matches!(
                (obj, prop),
                ("Date", "now") | ("Math", "random") | ("process", "env")
            );
            if matched {
                let label = format!("{obj}.{prop}");
                self.signals.push(StateSignal {
                    kind: StateSignalKind::EnvClockRandom,
                    line: self.index.line_of_byte(expr.span.start as usize),
                    name: label.clone(),
                    detail: label,
                    count: 0,
                });
            }
        }
        walk::walk_static_member_expression(self, expr);
    }

    fn visit_class(&mut self, cls: &oxc_ast::ast::Class<'b>) {
        if let Some(id) = &cls.id {
            let mut bool_fields = BTreeSet::new();
            for el in &cls.body.body {
                if let ClassElement::PropertyDefinition(prop) = el {
                    let is_bool = prop
                        .type_annotation
                        .as_ref()
                        .is_some_and(|ta| matches!(ta.type_annotation, TSType::TSBooleanKeyword(_)))
                        || prop
                            .value
                            .as_ref()
                            .is_some_and(|v| matches!(v, Expression::BooleanLiteral(_)));
                    if is_bool {
                        if let Some(k) = prop_key_name(&prop.key) {
                            bool_fields.insert(k);
                        }
                    }
                }
            }
            if bool_fields.len() >= FLAG_CLUSTER_THRESHOLD {
                let preview: Vec<&str> = bool_fields.iter().take(6).map(String::as_str).collect();
                self.signals.push(StateSignal {
                    kind: StateSignalKind::FlagCluster,
                    line: self.index.line_of_byte(cls.span.start as usize),
                    name: id.name.as_str().to_string(),
                    detail: preview.join(", "),
                    count: bool_fields.len(),
                });
            }
        }
        walk::walk_class(self, cls);
    }

    fn visit_ts_interface_declaration(
        &mut self,
        iface: &oxc_ast::ast::TSInterfaceDeclaration<'b>,
    ) {
        let mut bool_fields = BTreeSet::new();
        for sig in &iface.body.body {
            if let TSSignature::TSPropertySignature(prop) = sig {
                if prop
                    .type_annotation
                    .as_ref()
                    .is_some_and(|ta| matches!(ta.type_annotation, TSType::TSBooleanKeyword(_)))
                {
                    if let Some(k) = prop_key_name(&prop.key) {
                        bool_fields.insert(k);
                    }
                }
            }
        }
        if bool_fields.len() >= FLAG_CLUSTER_THRESHOLD {
            let preview: Vec<&str> = bool_fields.iter().take(6).map(String::as_str).collect();
            self.signals.push(StateSignal {
                kind: StateSignalKind::FlagCluster,
                line: self.index.line_of_byte(iface.span.start as usize),
                name: iface.id.name.as_str().to_string(),
                detail: preview.join(", "),
                count: bool_fields.len(),
            });
        }
        walk::walk_ts_interface_declaration(self, iface);
    }
}

fn binding_ident_name<'a>(pattern: &'a BindingPattern<'a>) -> Option<&'a str> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

fn shared_collection_ctor(expr: &Expression<'_>) -> Option<&'static str> {
    let Expression::NewExpression(new_expr) = expr else {
        return None;
    };
    let Expression::Identifier(id) = &new_expr.callee else {
        return None;
    };
    match id.name.as_str() {
        "Map" => Some("Map"),
        "Set" => Some("Set"),
        "WeakMap" => Some("WeakMap"),
        "WeakSet" => Some("WeakSet"),
        _ => None,
    }
}

fn prop_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.as_str().to_string()),
        PropertyKey::StringLiteral(s) => s.value.as_str().map(str::to_string),
        _ => None,
    }
}
