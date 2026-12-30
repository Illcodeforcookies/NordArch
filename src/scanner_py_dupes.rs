use crate::schema::{
    build_function_fingerprint, coarse_type_code, format_fn_shape, FunctionFingerprint, LineIndex,
    NormToken,
};
use rustpython_parser::ast::{self, Ranged};

pub(super) fn extract_py_functions(source: &str, suite: &[ast::Stmt]) -> Vec<FunctionFingerprint> {
    let index = LineIndex::from_source(source);
    let mut out = Vec::new();
    walk_py_defs(source, &index, suite, None, &mut out);
    out.sort();
    out.dedup();
    out
}

fn walk_py_defs(
    source: &str,
    index: &LineIndex<'_>,
    stmts: &[ast::Stmt],
    owner: Option<&str>,
    out: &mut Vec<FunctionFingerprint>,
) {
    for stmt in stmts {
        match stmt {
            ast::Stmt::FunctionDef(f) => {
                if let Some(fp) = fingerprint_py_fn(
                    source,
                    index,
                    f.name.as_str(),
                    owner,
                    f.range.start().to_usize(),
                    f.range.end().to_usize(),
                    &f.args,
                    f.returns.as_deref(),
                    &f.body,
                ) {
                    out.push(fp);
                }
            }
            ast::Stmt::AsyncFunctionDef(f) => {
                if let Some(fp) = fingerprint_py_fn(
                    source,
                    index,
                    f.name.as_str(),
                    owner,
                    f.range.start().to_usize(),
                    f.range.end().to_usize(),
                    &f.args,
                    f.returns.as_deref(),
                    &f.body,
                ) {
                    out.push(fp);
                }
            }
            ast::Stmt::ClassDef(c) => {
                walk_py_defs(source, index, &c.body, Some(c.name.as_str()), out);
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fingerprint_py_fn(
    source: &str,
    index: &LineIndex<'_>,
    name: &str,
    owner: Option<&str>,
    start_byte: usize,
    end_byte: usize,
    args: &ast::Arguments,
    returns: Option<&ast::Expr>,
    body: &[ast::Stmt],
) -> Option<FunctionFingerprint> {
    let line = index.line_of_byte(start_byte);
    let end_line = index.line_of_byte(end_byte.saturating_sub(1).max(start_byte));
    let is_public = !name.starts_with('_');

    let mut param_codes = Vec::new();
    let all_args = args
        .posonlyargs
        .iter()
        .chain(args.args.iter())
        .chain(args.kwonlyargs.iter());
    for (idx, arg) in all_args.enumerate() {
        let arg_name = arg.def.arg.as_str();
        if idx == 0 && owner.is_some() && matches!(arg_name, "self" | "cls") {
            continue;
        }
        let code = arg
            .def
            .annotation
            .as_deref()
            .map(|e| coarse_py_expr_type(source, e))
            .unwrap_or('_');
        param_codes.push(code);
    }
    let ret_code = returns
        .map(|e| coarse_py_expr_type(source, e))
        .unwrap_or('_');
    let param_count = param_codes.len().min(u8::MAX as usize) as u8;
    let shape = format_fn_shape(&param_codes, ret_code);

    let mut collector = PyTokCollector::default();
    collector.walk_body(body, true);

    build_function_fingerprint(
        name.to_string(),
        owner.map(str::to_string),
        line,
        end_line.max(line),
        is_public,
        param_count,
        shape,
        &collector.tokens,
        &collector.calls,
    )
}

fn coarse_py_expr_type(source: &str, expr: &ast::Expr) -> char {
    let start = expr.range().start().to_usize();
    let end = expr.range().end().to_usize();
    source
        .get(start..end)
        .map(coarse_type_code)
        .unwrap_or('_')
}

#[derive(Default)]
struct PyTokCollector {
    tokens: Vec<NormToken>,
    calls: Vec<String>,
}

impl PyTokCollector {
    fn walk_body(&mut self, stmts: &[ast::Stmt], skip_docstring: bool) {
        self.tokens.push(NormToken::BlockOpen);
        for (idx, stmt) in stmts.iter().enumerate() {
            if skip_docstring && idx == 0 {
                if let ast::Stmt::Expr(e) = stmt {
                    if let ast::Expr::Constant(c) = e.value.as_ref() {
                        if matches!(c.value, ast::Constant::Str(_)) {
                            continue;
                        }
                    }
                }
            }
            self.walk_stmt(stmt);
        }
        self.tokens.push(NormToken::BlockClose);
    }

    fn walk_stmt(&mut self, stmt: &ast::Stmt) {
        match stmt {
            ast::Stmt::If(s) => {
                self.tokens.push(NormToken::If);
                self.walk_expr(&s.test);
                self.walk_body(&s.body, false);
                if !s.orelse.is_empty() {
                    self.tokens.push(NormToken::Else);
                    self.walk_body(&s.orelse, false);
                }
            }
            ast::Stmt::For(s) => {
                self.tokens.push(NormToken::For);
                self.walk_expr(&s.target);
                self.walk_expr(&s.iter);
                self.walk_body(&s.body, false);
            }
            ast::Stmt::AsyncFor(s) => {
                self.tokens.push(NormToken::For);
                self.walk_expr(&s.target);
                self.walk_expr(&s.iter);
                self.walk_body(&s.body, false);
            }
            ast::Stmt::While(s) => {
                self.tokens.push(NormToken::While);
                self.walk_expr(&s.test);
                self.walk_body(&s.body, false);
            }
            ast::Stmt::Match(s) => {
                self.tokens.push(NormToken::Match);
                self.walk_expr(&s.subject);
                self.tokens.push(NormToken::BlockOpen);
                for case in &s.cases {
                    self.tokens.push(NormToken::Case);
                    self.walk_body(&case.body, false);
                }
                self.tokens.push(NormToken::BlockClose);
            }
            ast::Stmt::Return(s) => {
                self.tokens.push(NormToken::Return);
                if let Some(v) = &s.value {
                    self.walk_expr(v);
                }
            }
            ast::Stmt::Break(_) => self.tokens.push(NormToken::Break),
            ast::Stmt::Continue(_) => self.tokens.push(NormToken::Continue),
            ast::Stmt::Raise(_) => self.tokens.push(NormToken::Throw),
            ast::Stmt::Try(s) => {
                self.tokens.push(NormToken::Try);
                self.walk_body(&s.body, false);
                for h in &s.handlers {
                    self.tokens.push(NormToken::Catch);
                    let ast::ExceptHandler::ExceptHandler(eh) = h;
                    self.walk_body(&eh.body, false);
                }
            }
            ast::Stmt::Assign(s) => {
                self.tokens.push(NormToken::Let);
                for t in &s.targets {
                    self.walk_expr(t);
                }
                self.tokens.push(NormToken::Assign);
                self.walk_expr(&s.value);
            }
            ast::Stmt::AnnAssign(s) => {
                self.tokens.push(NormToken::Let);
                self.walk_expr(&s.target);
                if let Some(v) = &s.value {
                    self.tokens.push(NormToken::Assign);
                    self.walk_expr(v);
                }
            }
            ast::Stmt::AugAssign(s) => {
                self.walk_expr(&s.target);
                self.tokens.push(map_py_op(&s.op));
                self.walk_expr(&s.value);
            }
            ast::Stmt::Expr(s) => self.walk_expr(&s.value),
            ast::Stmt::With(s) => self.walk_body(&s.body, false),
            ast::Stmt::AsyncWith(s) => self.walk_body(&s.body, false),
            _ => {}
        }
    }

    fn walk_expr(&mut self, expr: &ast::Expr) {
        match expr {
            ast::Expr::Name(_) => self.tokens.push(NormToken::Ident),
            ast::Expr::Constant(c) => self.tokens.push(match c.value {
                ast::Constant::Str(_) | ast::Constant::Bytes(_) => NormToken::LitStr,
                ast::Constant::Int(_) | ast::Constant::Float(_) | ast::Constant::Complex { .. } => {
                    NormToken::LitNum
                }
                ast::Constant::Bool(_) => NormToken::LitBool,
                ast::Constant::None => NormToken::LitNull,
                _ => NormToken::Ident,
            }),
            ast::Expr::BinOp(b) => {
                self.walk_expr(&b.left);
                self.tokens.push(map_py_op(&b.op));
                self.walk_expr(&b.right);
            }
            ast::Expr::BoolOp(b) => {
                for (idx, v) in b.values.iter().enumerate() {
                    if idx > 0 {
                        self.tokens.push(NormToken::BinLogic);
                    }
                    self.walk_expr(v);
                }
            }
            ast::Expr::UnaryOp(u) => {
                self.tokens.push(NormToken::UnOp);
                self.walk_expr(&u.operand);
            }
            ast::Expr::Compare(c) => {
                self.walk_expr(&c.left);
                for (op, comp) in c.ops.iter().zip(c.comparators.iter()) {
                    self.tokens.push(match op {
                        ast::CmpOp::Eq | ast::CmpOp::Is => NormToken::BinEq,
                        ast::CmpOp::NotEq | ast::CmpOp::IsNot => NormToken::BinNe,
                        _ => NormToken::BinOrd,
                    });
                    self.walk_expr(comp);
                }
            }
            ast::Expr::Call(c) => {
                match c.func.as_ref() {
                    ast::Expr::Name(n) => self.calls.push(n.id.to_string()),
                    ast::Expr::Attribute(a) => self.calls.push(a.attr.to_string()),
                    _ => {}
                }
                self.walk_expr(&c.func);
                self.tokens.push(NormToken::Call);
                for a in &c.args {
                    self.walk_expr(a);
                    self.tokens.push(NormToken::Comma);
                }
                for kw in &c.keywords {
                    self.walk_expr(&kw.value);
                    self.tokens.push(NormToken::Comma);
                }
            }
            ast::Expr::Attribute(a) => {
                self.walk_expr(&a.value);
                self.tokens.push(NormToken::Member);
                self.tokens.push(NormToken::Ident);
            }
            ast::Expr::Subscript(s) => {
                self.walk_expr(&s.value);
                self.tokens.push(NormToken::Index);
                self.walk_expr(&s.slice);
            }
            ast::Expr::List(l) => {
                self.tokens.push(NormToken::ArrayLit);
                for e in &l.elts {
                    self.walk_expr(e);
                    self.tokens.push(NormToken::Comma);
                }
            }
            ast::Expr::Tuple(t) => {
                self.tokens.push(NormToken::ArrayLit);
                for e in &t.elts {
                    self.walk_expr(e);
                    self.tokens.push(NormToken::Comma);
                }
            }
            ast::Expr::Dict(d) => {
                self.tokens.push(NormToken::StructLit);
                for v in &d.values {
                    self.walk_expr(v);
                    self.tokens.push(NormToken::Comma);
                }
            }
            ast::Expr::Lambda(l) => {
                self.tokens.push(NormToken::Lambda);
                self.walk_expr(&l.body);
            }
            ast::Expr::IfExp(i) => {
                self.tokens.push(NormToken::If);
                self.walk_expr(&i.test);
                self.walk_expr(&i.body);
                self.tokens.push(NormToken::Else);
                self.walk_expr(&i.orelse);
            }
            ast::Expr::Await(a) => {
                self.walk_expr(&a.value);
                self.tokens.push(NormToken::Await);
            }
            ast::Expr::Yield(y) => {
                self.tokens.push(NormToken::Yield);
                if let Some(v) = &y.value {
                    self.walk_expr(v);
                }
            }
            ast::Expr::JoinedStr(_) => self.tokens.push(NormToken::LitStr),
            _ => {}
        }
    }
}

fn map_py_op(op: &ast::Operator) -> NormToken {
    match op {
        ast::Operator::Add => NormToken::BinAdd,
        ast::Operator::Sub => NormToken::BinSub,
        ast::Operator::Mult | ast::Operator::MatMult => NormToken::BinMul,
        ast::Operator::Div | ast::Operator::FloorDiv => NormToken::BinDiv,
        ast::Operator::Mod => NormToken::BinMod,
        _ => NormToken::BinBit,
    }
}
