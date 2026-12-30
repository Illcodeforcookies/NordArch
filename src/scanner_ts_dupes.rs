use crate::schema::{
    build_function_fingerprint, coarse_type_code, format_fn_shape, FunctionFingerprint, LineIndex,
    NormToken,
};
use oxc_ast::ast::{
    AssignmentOperator, BinaryOperator, BindingPattern, ClassElement, Declaration,
    ExportDefaultDeclarationKind, Expression, Function, Program, PropertyKey, Statement,
    TSTypeAnnotation, UnaryOperator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

pub(super) fn extract_ts_functions(source: &str, program: &Program<'_>) -> Vec<FunctionFingerprint> {
    let index = LineIndex::from_source(source);
    let mut out = Vec::new();
    for stmt in &program.body {
        match stmt {
            Statement::FunctionDeclaration(f) => {
                push_fn(source, &index, f, None, false, &mut out);
            }
            Statement::ClassDeclaration(c) => {
                let owner = c.id.as_ref().map(|i| i.name.as_str());
                collect_class_methods(source, &index, c, owner, &mut out);
            }
            Statement::VariableDeclaration(v) => {
                collect_var_fns(source, &index, v, false, &mut out);
            }
            Statement::ExportDeclaration(exp) => match &exp.declaration {
                Declaration::FunctionDeclaration(f) => {
                    push_fn(source, &index, f, None, true, &mut out);
                }
                Declaration::ClassDeclaration(c) => {
                    let owner = c.id.as_ref().map(|i| i.name.as_str());
                    collect_class_methods(source, &index, c, owner, &mut out);
                }
                Declaration::VariableDeclaration(v) => {
                    collect_var_fns(source, &index, v, true, &mut out);
                }
                _ => {}
            },
            Statement::ExportDefaultDeclaration(exp) => match &exp.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    push_fn(source, &index, f, None, true, &mut out);
                }
                ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                    let owner = c.id.as_ref().map(|i| i.name.as_str());
                    collect_class_methods(source, &index, c, owner, &mut out);
                }
                _ => {}
            },
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

fn collect_class_methods(
    source: &str,
    index: &LineIndex<'_>,
    c: &oxc_ast::ast::Class<'_>,
    owner: Option<&str>,
    out: &mut Vec<FunctionFingerprint>,
) {
    for el in &c.body.body {
        if let ClassElement::MethodDefinition(m) = el {
            let name = match &m.key {
                PropertyKey::StaticIdentifier(id) => id.name.as_str().to_string(),
                _ => continue,
            };
            let Some(body) = &m.value.body else {
                continue;
            };
            let is_pub = !matches!(m.accessibility, Some(oxc_ast::ast::TSAccessibility::Private));
            let line = index.line_of_byte(m.span.start as usize);
            let end_line = index.line_of_byte(m.span.end.saturating_sub(1) as usize);
            let param_codes = param_codes_from_ts(source, &m.value.params.items);
            let ret_code = ret_code_from_ts(source, m.value.return_type.as_deref());
            let mut collector = TsTokCollector::default();
            collector.visit_function_body(body);
            if let Some(fp) = build_function_fingerprint(
                name,
                owner.map(str::to_string),
                line,
                end_line.max(line),
                is_pub,
                param_codes.len().min(u8::MAX as usize) as u8,
                format_fn_shape(&param_codes, ret_code),
                &collector.tokens,
                &collector.calls,
            ) {
                out.push(fp);
            }
        }
    }
}

fn collect_var_fns(
    source: &str,
    index: &LineIndex<'_>,
    v: &oxc_ast::ast::VariableDeclaration<'_>,
    is_pub: bool,
    out: &mut Vec<FunctionFingerprint>,
) {
    for decl in &v.declarations {
        let name = match &decl.id {
            BindingPattern::BindingIdentifier(id) => id.name.as_str().to_string(),
            _ => continue,
        };
        let Some(init) = &decl.init else {
            continue;
        };
        match init {
            Expression::ArrowFunctionExpression(arrow) => {
                let line = index.line_of_byte(decl.span.start as usize);
                let end_line = index.line_of_byte(arrow.span.end.saturating_sub(1) as usize);
                let param_codes = param_codes_from_ts(source, &arrow.params.items);
                let ret_code = ret_code_from_ts(source, arrow.return_type.as_deref());
                let mut collector = TsTokCollector::default();
                collector.visit_arrow_function_body(&arrow.body);
                if let Some(fp) = build_function_fingerprint(
                    name,
                    None,
                    line,
                    end_line.max(line),
                    is_pub,
                    param_codes.len().min(u8::MAX as usize) as u8,
                    format_fn_shape(&param_codes, ret_code),
                    &collector.tokens,
                    &collector.calls,
                ) {
                    out.push(fp);
                }
            }
            Expression::FunctionExpression(f) => {
                push_fn_named(source, index, name, f, None, is_pub, out);
            }
            _ => {}
        }
    }
}

fn push_fn(
    source: &str,
    index: &LineIndex<'_>,
    f: &Function<'_>,
    owner: Option<&str>,
    is_pub: bool,
    out: &mut Vec<FunctionFingerprint>,
) {
    let name = f
        .id
        .as_ref()
        .map(|i| i.name.as_str().to_string())
        .unwrap_or_else(|| "default".to_string());
    push_fn_named(source, index, name, f, owner, is_pub, out);
}

fn push_fn_named(
    source: &str,
    index: &LineIndex<'_>,
    name: String,
    f: &Function<'_>,
    owner: Option<&str>,
    is_pub: bool,
    out: &mut Vec<FunctionFingerprint>,
) {
    let Some(body) = &f.body else {
        return;
    };
    let line = index.line_of_byte(f.span.start as usize);
    let end_line = index.line_of_byte(f.span.end.saturating_sub(1) as usize);
    let param_codes = param_codes_from_ts(source, &f.params.items);
    let ret_code = ret_code_from_ts(source, f.return_type.as_deref());
    let mut collector = TsTokCollector::default();
    collector.visit_function_body(body);
    if let Some(fp) = build_function_fingerprint(
        name,
        owner.map(str::to_string),
        line,
        end_line.max(line),
        is_pub,
        param_codes.len().min(u8::MAX as usize) as u8,
        format_fn_shape(&param_codes, ret_code),
        &collector.tokens,
        &collector.calls,
    ) {
        out.push(fp);
    }
}

fn param_codes_from_ts(source: &str, params: &[oxc_ast::ast::FormalParameter<'_>]) -> Vec<char> {
    params
        .iter()
        .map(|p| {
            p.type_annotation
                .as_deref()
                .map(|ta| coarse_ts_type(source, ta))
                .unwrap_or('_')
        })
        .collect()
}

fn ret_code_from_ts(source: &str, ret: Option<&TSTypeAnnotation<'_>>) -> char {
    ret.map(|ta| coarse_ts_type(source, ta)).unwrap_or('_')
}

fn coarse_ts_type(source: &str, ta: &TSTypeAnnotation<'_>) -> char {
    let sp = ta.type_annotation.span();
    source
        .get(sp.start as usize..sp.end as usize)
        .map(coarse_type_code)
        .unwrap_or('_')
}

#[derive(Default)]
struct TsTokCollector {
    tokens: Vec<NormToken>,
    calls: Vec<String>,
}

impl<'a> Visit<'a> for TsTokCollector {
    fn visit_block_statement(&mut self, b: &oxc_ast::ast::BlockStatement<'a>) {
        self.tokens.push(NormToken::BlockOpen);
        walk::walk_block_statement(self, b);
        self.tokens.push(NormToken::BlockClose);
    }

    fn visit_if_statement(&mut self, s: &oxc_ast::ast::IfStatement<'a>) {
        self.tokens.push(NormToken::If);
        self.visit_expression(&s.test);
        self.visit_statement(&s.consequent);
        if let Some(alt) = &s.alternate {
            self.tokens.push(NormToken::Else);
            self.visit_statement(alt);
        }
    }

    fn visit_for_statement(&mut self, s: &oxc_ast::ast::ForStatement<'a>) {
        self.tokens.push(NormToken::For);
        walk::walk_for_statement(self, s);
    }

    fn visit_for_of_statement(&mut self, s: &oxc_ast::ast::ForOfStatement<'a>) {
        self.tokens.push(NormToken::For);
        self.tokens.push(NormToken::Ident);
        self.visit_expression(&s.right);
        self.visit_statement(&s.body);
    }

    fn visit_for_in_statement(&mut self, s: &oxc_ast::ast::ForInStatement<'a>) {
        self.tokens.push(NormToken::For);
        self.tokens.push(NormToken::Ident);
        self.visit_expression(&s.right);
        self.visit_statement(&s.body);
    }

    fn visit_while_statement(&mut self, s: &oxc_ast::ast::WhileStatement<'a>) {
        self.tokens.push(NormToken::While);
        walk::walk_while_statement(self, s);
    }

    fn visit_switch_statement(&mut self, s: &oxc_ast::ast::SwitchStatement<'a>) {
        self.tokens.push(NormToken::Match);
        self.visit_expression(&s.discriminant);
        self.tokens.push(NormToken::BlockOpen);
        for case in &s.cases {
            self.tokens.push(NormToken::Case);
            walk::walk_switch_case(self, case);
        }
        self.tokens.push(NormToken::BlockClose);
    }

    fn visit_return_statement(&mut self, s: &oxc_ast::ast::ReturnStatement<'a>) {
        self.tokens.push(NormToken::Return);
        walk::walk_return_statement(self, s);
    }

    fn visit_break_statement(&mut self, _s: &oxc_ast::ast::BreakStatement<'a>) {
        self.tokens.push(NormToken::Break);
    }

    fn visit_continue_statement(&mut self, _s: &oxc_ast::ast::ContinueStatement<'a>) {
        self.tokens.push(NormToken::Continue);
    }

    fn visit_throw_statement(&mut self, s: &oxc_ast::ast::ThrowStatement<'a>) {
        self.tokens.push(NormToken::Throw);
        walk::walk_throw_statement(self, s);
    }

    fn visit_try_statement(&mut self, s: &oxc_ast::ast::TryStatement<'a>) {
        self.tokens.push(NormToken::Try);
        self.visit_block_statement(&s.block);
        if let Some(h) = &s.handler {
            self.tokens.push(NormToken::Catch);
            self.visit_block_statement(&h.body);
        }
    }

    fn visit_variable_declarator(&mut self, d: &oxc_ast::ast::VariableDeclarator<'a>) {
        self.tokens.push(NormToken::Let);
        self.tokens.push(NormToken::Ident);
        if let Some(init) = &d.init {
            self.tokens.push(NormToken::Assign);
            self.visit_expression(init);
        }
    }

    fn visit_assignment_expression(&mut self, e: &oxc_ast::ast::AssignmentExpression<'a>) {
        self.visit_assignment_target(&e.left);
        self.tokens.push(match e.operator {
            AssignmentOperator::Addition => NormToken::BinAdd,
            AssignmentOperator::Subtraction => NormToken::BinSub,
            AssignmentOperator::Multiplication => NormToken::BinMul,
            AssignmentOperator::Division => NormToken::BinDiv,
            _ => NormToken::Assign,
        });
        self.visit_expression(&e.right);
    }

    fn visit_binary_expression(&mut self, e: &oxc_ast::ast::BinaryExpression<'a>) {
        self.visit_expression(&e.left);
        self.tokens.push(match e.operator {
            BinaryOperator::Addition => NormToken::BinAdd,
            BinaryOperator::Subtraction => NormToken::BinSub,
            BinaryOperator::Multiplication => NormToken::BinMul,
            BinaryOperator::Division => NormToken::BinDiv,
            BinaryOperator::Remainder => NormToken::BinMod,
            BinaryOperator::Equality | BinaryOperator::StrictEquality => NormToken::BinEq,
            BinaryOperator::Inequality | BinaryOperator::StrictInequality => NormToken::BinNe,
            BinaryOperator::LessThan
            | BinaryOperator::LessEqualThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::GreaterEqualThan => NormToken::BinOrd,
            _ => NormToken::BinBit,
        });
        self.visit_expression(&e.right);
    }

    fn visit_logical_expression(&mut self, e: &oxc_ast::ast::LogicalExpression<'a>) {
        self.visit_expression(&e.left);
        self.tokens.push(NormToken::BinLogic);
        self.visit_expression(&e.right);
    }

    fn visit_unary_expression(&mut self, e: &oxc_ast::ast::UnaryExpression<'a>) {
        if !matches!(e.operator, UnaryOperator::Void) {
            self.tokens.push(NormToken::UnOp);
        }
        self.visit_expression(&e.argument);
    }

    fn visit_call_expression(&mut self, c: &oxc_ast::ast::CallExpression<'a>) {
        match &c.callee {
            Expression::Identifier(id) => self.calls.push(id.name.as_str().to_string()),
            Expression::StaticMemberExpression(m) => self.calls.push(m.property.name.as_str().to_string()),
            _ => {}
        }
        self.visit_expression(&c.callee);
        self.tokens.push(NormToken::Call);
        for a in &c.arguments {
            walk::walk_argument(self, a);
            self.tokens.push(NormToken::Comma);
        }
    }

    fn visit_static_member_expression(&mut self, m: &oxc_ast::ast::StaticMemberExpression<'a>) {
        self.visit_expression(&m.object);
        self.tokens.push(NormToken::Member);
        self.tokens.push(NormToken::Ident);
    }

    fn visit_computed_member_expression(&mut self, m: &oxc_ast::ast::ComputedMemberExpression<'a>) {
        self.visit_expression(&m.object);
        self.tokens.push(NormToken::Index);
        self.visit_expression(&m.expression);
    }

    fn visit_arrow_function_expression(&mut self, a: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
        self.tokens.push(NormToken::Lambda);
        walk::walk_arrow_function_expression(self, a);
    }

    fn visit_await_expression(&mut self, a: &oxc_ast::ast::AwaitExpression<'a>) {
        self.visit_expression(&a.argument);
        self.tokens.push(NormToken::Await);
    }

    fn visit_array_expression(&mut self, a: &oxc_ast::ast::ArrayExpression<'a>) {
        self.tokens.push(NormToken::ArrayLit);
        walk::walk_array_expression(self, a);
    }

    fn visit_object_expression(&mut self, o: &oxc_ast::ast::ObjectExpression<'a>) {
        self.tokens.push(NormToken::StructLit);
        walk::walk_object_expression(self, o);
    }

    fn visit_identifier_reference(&mut self, _id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.tokens.push(NormToken::Ident);
    }

    fn visit_string_literal(&mut self, _s: &oxc_ast::ast::StringLiteral<'a>) {
        self.tokens.push(NormToken::LitStr);
    }

    fn visit_numeric_literal(&mut self, _n: &oxc_ast::ast::NumericLiteral<'a>) {
        self.tokens.push(NormToken::LitNum);
    }

    fn visit_boolean_literal(&mut self, _b: &oxc_ast::ast::BooleanLiteral) {
        self.tokens.push(NormToken::LitBool);
    }

    fn visit_null_literal(&mut self, _n: &oxc_ast::ast::NullLiteral) {
        self.tokens.push(NormToken::LitNull);
    }
}
