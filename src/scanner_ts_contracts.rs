use crate::schema::{
    extract_preceding_comment, normalize_signature, sort_contracts, CommentStyle, ContractItem,
    ContractKind, ContractMember, LineIndex,
};
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, ClassElement, Declaration, ExportDefaultDeclarationKind,
    Expression, MethodDefinitionKind, ModuleExportName, ObjectPropertyKind, Program, PropertyKey,
    Statement, TSAccessibility, TSSignature,
};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

pub(super) fn extract_ts_contracts(source: &str, program: &Program<'_>) -> Vec<ContractItem> {
    let index = LineIndex::from_source(source);
    let mut local_decls: BTreeMap<String, ContractItem> = BTreeMap::new();
    let mut out = Vec::new();

    for stmt in &program.body {
        match stmt {
            Statement::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    let name = id.name.as_str().to_string();
                    let body_start = f.body.as_ref().map(|b| b.span.start as usize).unwrap_or(f.span.end as usize);
                    local_decls.insert(name.clone(), make_item(&index, name, ContractKind::Function, f.span.start as usize, body_start, Vec::new()));
                }
            }
            Statement::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    let name = id.name.as_str().to_string();
                    let body_start = c.body.span.start as usize;
                    let members = extract_class_members(&index, c);
                    local_decls.insert(name.clone(), make_item(&index, name, ContractKind::Class, c.span.start as usize, body_start, members));
                }
            }
            Statement::TSTypeAliasDeclaration(t) => {
                let name = t.id.name.as_str().to_string();
                local_decls.insert(name.clone(), make_item(&index, name, ContractKind::Type, t.span.start as usize, t.span.end as usize, Vec::new()));
            }
            Statement::TSInterfaceDeclaration(i) => {
                let name = i.id.name.as_str().to_string();
                let members = extract_interface_members(&index, i);
                local_decls.insert(name.clone(), make_item(&index, name, ContractKind::Interface, i.span.start as usize, i.body.span.start as usize, members));
            }
            Statement::TSEnumDeclaration(e) => {
                let name = e.id.name.as_str().to_string();
                let members = extract_enum_members(&index, e);
                local_decls.insert(name.clone(), make_item(&index, name, ContractKind::Enum, e.span.start as usize, e.body.span.start as usize, members));
            }
            Statement::VariableDeclaration(v) => {
                for item in extract_var_contracts(&index, v, v.span.start as usize) {
                    local_decls.insert(item.name.clone(), item);
                }
            }
            Statement::ExportDeclaration(exp) => {
                collect_export_decl(&index, exp.span.start as usize, &exp.declaration, &mut out);
            }
            Statement::ExportNamedDeclaration(exp) => {
                for spec in &exp.specifiers {
                    let local = module_export_name(&spec.local);
                    let exported = module_export_name(&spec.exported);
                    if let Some(mut item) = local_decls.get(&local).cloned() {
                        item.name = exported;
                        out.push(item);
                    }
                }
            }
            Statement::ExportDefaultDeclaration(exp) => {
                let start = exp.span.start as usize;
                match &exp.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        let name = f.id.as_ref().map(|i| i.name.as_str()).unwrap_or("default").to_string();
                        let end = f.body.as_ref().map(|b| b.span.start as usize).unwrap_or(f.span.end as usize);
                        out.push(make_item(&index, name, ContractKind::Function, start, end, Vec::new()));
                    }
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                        let name = c.id.as_ref().map(|i| i.name.as_str()).unwrap_or("default").to_string();
                        let members = extract_class_members(&index, c);
                        out.push(make_item(&index, name, ContractKind::Class, start, c.body.span.start as usize, members));
                    }
                    ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) => {
                        let name = i.id.name.as_str().to_string();
                        let members = extract_interface_members(&index, i);
                        out.push(make_item(&index, name, ContractKind::Interface, start, i.body.span.start as usize, members));
                    }
                    ExportDefaultDeclarationKind::Identifier(id) => {
                        let name = id.name.as_str();
                        if let Some(mut item) = local_decls.get(name).cloned() {
                            item.name = "default".to_string();
                            out.push(item);
                        }
                    }
                    _ => {}
                }
            }
            Statement::ExpressionStatement(es) => {
                if let Expression::AssignmentExpression(assign) = &es.expression {
                    collect_cjs_contracts(&index, assign, &local_decls, &mut out);
                }
            }
            _ => {}
        }
    }

    sort_contracts(&mut out);
    out
}

fn collect_export_decl(
    index: &LineIndex<'_>,
    export_start: usize,
    decl: &Declaration<'_>,
    out: &mut Vec<ContractItem>,
) {
    match decl {
        Declaration::FunctionDeclaration(f) => {
            if let Some(id) = &f.id {
                let end = f.body.as_ref().map(|b| b.span.start as usize).unwrap_or(f.span.end as usize);
                out.push(make_item(index, id.name.as_str().to_string(), ContractKind::Function, export_start, end, Vec::new()));
            }
        }
        Declaration::ClassDeclaration(c) => {
            if let Some(id) = &c.id {
                let members = extract_class_members(index, c);
                out.push(make_item(index, id.name.as_str().to_string(), ContractKind::Class, export_start, c.body.span.start as usize, members));
            }
        }
        Declaration::TSTypeAliasDeclaration(t) => {
            out.push(make_item(index, t.id.name.as_str().to_string(), ContractKind::Type, export_start, t.span.end as usize, Vec::new()));
        }
        Declaration::TSInterfaceDeclaration(i) => {
            let members = extract_interface_members(index, i);
            out.push(make_item(index, i.id.name.as_str().to_string(), ContractKind::Interface, export_start, i.body.span.start as usize, members));
        }
        Declaration::TSEnumDeclaration(e) => {
            let members = extract_enum_members(index, e);
            out.push(make_item(index, e.id.name.as_str().to_string(), ContractKind::Enum, export_start, e.body.span.start as usize, members));
        }
        Declaration::VariableDeclaration(v) => {
            out.extend(extract_var_contracts(index, v, export_start));
        }
        _ => {}
    }
}

fn extract_var_contracts(
    index: &LineIndex<'_>,
    v: &oxc_ast::ast::VariableDeclaration<'_>,
    stmt_start: usize,
) -> Vec<ContractItem> {
    let mut out = Vec::new();
    for decl in &v.declarations {
        if let BindingPattern::BindingIdentifier(id) = &decl.id {
            let name = id.name.as_str().to_string();
            let (kind, sig_end) = match &decl.init {
                Some(Expression::ArrowFunctionExpression(af)) => {
                    let body_start = af.body.span().start as usize;
                    (ContractKind::Function, body_start)
                }
                Some(Expression::FunctionExpression(fe)) => {
                    let body_start = fe.body.as_ref().map(|b| b.span.start as usize).unwrap_or(decl.span.end as usize);
                    (ContractKind::Function, body_start)
                }
                _ => (ContractKind::Const, decl.span.end as usize),
            };
            out.push(make_item(index, name, kind, stmt_start, sig_end, Vec::new()));
        }
    }
    out
}

fn extract_class_members(
    index: &LineIndex<'_>,
    c: &oxc_ast::ast::Class<'_>,
) -> Vec<ContractMember> {
    let mut members = Vec::new();
    for el in &c.body.body {
        match el {
            ClassElement::MethodDefinition(m) => {
                if matches!(m.accessibility, Some(TSAccessibility::Private | TSAccessibility::Protected)) {
                    continue;
                }
                let Some(name) = prop_key_name(&m.key) else { continue };
                let kind = match m.kind {
                    MethodDefinitionKind::Get | MethodDefinitionKind::Set => ContractKind::Property,
                    _ => ContractKind::Method,
                };
                let end = m.value.body.as_ref().map(|b| b.span.start as usize).unwrap_or(m.span.end as usize);
                members.push(make_member(index, name, kind, m.span.start as usize, end));
            }
            ClassElement::PropertyDefinition(p) => {
                if matches!(p.accessibility, Some(TSAccessibility::Private | TSAccessibility::Protected)) {
                    continue;
                }
                let Some(name) = prop_key_name(&p.key) else { continue };
                members.push(make_member(index, name, ContractKind::Property, p.span.start as usize, p.span.end as usize));
            }
            _ => {}
        }
    }
    members
}

fn extract_interface_members(
    index: &LineIndex<'_>,
    i: &oxc_ast::ast::TSInterfaceDeclaration<'_>,
) -> Vec<ContractMember> {
    let mut members = Vec::new();
    for sig in &i.body.body {
        match sig {
            TSSignature::TSPropertySignature(p) => {
                if let Some(name) = prop_key_name(&p.key) {
                    members.push(make_member(index, name, ContractKind::Property, p.span.start as usize, p.span.end as usize));
                }
            }
            TSSignature::TSMethodSignature(m) => {
                if let Some(name) = prop_key_name(&m.key) {
                    members.push(make_member(index, name, ContractKind::Method, m.span.start as usize, m.span.end as usize));
                }
            }
            _ => {}
        }
    }
    members
}

fn extract_enum_members(
    index: &LineIndex<'_>,
    e: &oxc_ast::ast::TSEnumDeclaration<'_>,
) -> Vec<ContractMember> {
    e.body
        .members
        .iter()
        .filter_map(|m| {
            let name = match &m.id {
                oxc_ast::ast::TSEnumMemberName::Identifier(id) => id.name.as_str().to_string(),
                oxc_ast::ast::TSEnumMemberName::String(s) => s.value.as_str()?.to_string(),
                _ => return None,
            };
            Some(make_member(index, name, ContractKind::Const, m.span.start as usize, m.span.end as usize))
        })
        .collect()
}

fn collect_cjs_contracts(
    index: &LineIndex<'_>,
    assign: &oxc_ast::ast::AssignmentExpression<'_>,
    local_decls: &BTreeMap<String, ContractItem>,
    out: &mut Vec<ContractItem>,
) {
    let AssignmentTarget::StaticMemberExpression(mem) = &assign.left else {
        return;
    };
    if matches!(&mem.object, Expression::Identifier(id) if id.name == "exports") {
        let name = mem.property.name.as_str().to_string();
        let (kind, end) = expr_contract_kind(&assign.right, assign.span.end as usize);
        out.push(make_item(index, name, kind, assign.span.start as usize, end, Vec::new()));
        return;
    }
    if mem.property.name == "exports" && matches!(&mem.object, Expression::Identifier(id) if id.name == "module") {
        if let Expression::ObjectExpression(obj) = &assign.right {
            for prop in &obj.properties {
                if let ObjectPropertyKind::ObjectProperty(p) = prop {
                    if let Some(name) = prop_key_name(&p.key) {
                        if let Some(item) = local_decls.get(&name) {
                            out.push(item.clone());
                        } else {
                            let (kind, end) = expr_contract_kind(&p.value, p.span.end as usize);
                            out.push(make_item(index, name, kind, p.span.start as usize, end, Vec::new()));
                        }
                    }
                }
            }
        }
    }
}

fn expr_contract_kind(expr: &Expression<'_>, fallback_end: usize) -> (ContractKind, usize) {
    match expr {
        Expression::FunctionExpression(f) => (
            ContractKind::Function,
            f.body.as_ref().map(|b| b.span.start as usize).unwrap_or(fallback_end),
        ),
        Expression::ArrowFunctionExpression(af) => (ContractKind::Function, af.body.span().start as usize),
        _ => (ContractKind::Const, fallback_end),
    }
}

fn make_item(
    index: &LineIndex<'_>,
    name: String,
    kind: ContractKind,
    start: usize,
    end: usize,
    members: Vec<ContractMember>,
) -> ContractItem {
    let line = index.line_of_byte(start);
    let sig = normalize_signature(index.slice_bytes(start, end).unwrap_or(&name), 160);
    let doc = extract_preceding_comment(index, line, CommentStyle::Slash);
    ContractItem {
        name,
        kind,
        line,
        signature: sig,
        doc,
        members,
    }
}

fn make_member(
    index: &LineIndex<'_>,
    name: String,
    kind: ContractKind,
    start: usize,
    end: usize,
) -> ContractMember {
    let line = index.line_of_byte(start);
    let sig = normalize_signature(index.slice_bytes(start, end).unwrap_or(&name), 140);
    let doc = extract_preceding_comment(index, line, CommentStyle::Slash);
    ContractMember {
        name,
        kind,
        line,
        signature: sig,
        doc,
    }
}

fn prop_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.as_str().to_string()),
        PropertyKey::StringLiteral(s) => s.value.as_str().map(str::to_string),
        _ => None,
    }
}

fn module_export_name(name: &ModuleExportName<'_>) -> String {
    match name {
        ModuleExportName::IdentifierName(n) => n.name.as_str().to_string(),
        ModuleExportName::IdentifierReference(n) => n.name.as_str().to_string(),
        ModuleExportName::StringLiteral(s) => s.value.as_str().unwrap_or_default().to_string(),
    }
}
