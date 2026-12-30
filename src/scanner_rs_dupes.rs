use super::scanner_rs_attrs::{impl_item_attrs, is_test_only_attrs, item_attrs, trait_item_attrs};
use crate::schema::{
    build_function_fingerprint, coarse_type_code, format_fn_shape, FunctionFingerprint, NormToken,
};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    BinOp, Expr, FnArg, ImplItem, Item, Lit, ReturnType, Signature, Stmt, TraitItem, Type, UnOp,
    Visibility,
};

pub(super) fn extract_rs_functions(file: &syn::File) -> Vec<FunctionFingerprint> {
    if is_test_only_attrs(&file.attrs) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for item in &file.items {
        if item_attrs(item).is_some_and(is_test_only_attrs) {
            continue;
        }
        match item {
            Item::Fn(f) => {
                let is_pub = !matches!(f.vis, Visibility::Inherited);
                if let Some(fp) = fingerprint_rs_fn(&f.sig, &f.block, None, is_pub) {
                    out.push(fp);
                }
            }
            Item::Impl(imp) => {
                let owner = extract_type_name(&imp.self_ty);
                for ii in &imp.items {
                    if impl_item_attrs(ii).is_some_and(is_test_only_attrs) {
                        continue;
                    }
                    if let ImplItem::Fn(m) = ii {
                        let is_pub = !matches!(m.vis, Visibility::Inherited) || imp.trait_.is_some();
                        if let Some(fp) =
                            fingerprint_rs_fn(&m.sig, &m.block, owner.clone(), is_pub)
                        {
                            out.push(fp);
                        }
                    }
                }
            }
            Item::Trait(tr) => {
                let owner = Some(tr.ident.to_string());
                for ti in &tr.items {
                    if trait_item_attrs(ti).is_some_and(is_test_only_attrs) {
                        continue;
                    }
                    if let TraitItem::Fn(m) = ti {
                        if let Some(body) = &m.default {
                            if let Some(fp) =
                                fingerprint_rs_fn(&m.sig, body, owner.clone(), true)
                            {
                                out.push(fp);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

fn fingerprint_rs_fn(
    sig: &Signature,
    block: &syn::Block,
    owner_type: Option<String>,
    is_public: bool,
) -> Option<FunctionFingerprint> {
    let line = sig.span().start().line;
    let end_line = block.span().end().line.max(line);
    let mut param_codes = Vec::new();
    for input in &sig.inputs {
        if let FnArg::Typed(pat_ty) = input {
            param_codes.push(coarse_rs_type(&pat_ty.ty));
        }
    }
    let ret_code = match &sig.output {
        ReturnType::Default => 'u',
        ReturnType::Type(_, ty) => coarse_rs_type(ty),
    };
    let param_count = param_codes.len().min(u8::MAX as usize) as u8;
    let shape = format_fn_shape(&param_codes, ret_code);

    let mut collector = RsTokCollector::default();
    collector.visit_block(block);
    build_function_fingerprint(
        sig.ident.to_string(),
        owner_type,
        line,
        end_line,
        is_public,
        param_count,
        shape,
        &collector.tokens,
        &collector.calls,
    )
}

fn extract_type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(tp) => tp.path.segments.last().map(|s| s.ident.to_string()),
        Type::Reference(r) => extract_type_name(&r.elem),
        _ => None,
    }
}

fn coarse_rs_type(ty: &Type) -> char {
    match ty {
        Type::Reference(r) => coarse_rs_type(&r.elem),
        Type::Slice(_) | Type::Array(_) => 'c',
        Type::Tuple(t) if t.elems.is_empty() => 'u',
        Type::Tuple(_) => 'c',
        Type::Path(tp) => tp
            .path
            .segments
            .last()
            .map(|s| coarse_type_code(&s.ident.to_string()))
            .unwrap_or('_'),
        _ => '_',
    }
}

#[derive(Default)]
struct RsTokCollector {
    tokens: Vec<NormToken>,
    calls: Vec<String>,
}

impl<'ast> Visit<'ast> for RsTokCollector {
    fn visit_block(&mut self, b: &'ast syn::Block) {
        self.tokens.push(NormToken::BlockOpen);
        visit::visit_block(self, b);
        self.tokens.push(NormToken::BlockClose);
    }

    fn visit_stmt(&mut self, s: &'ast Stmt) {
        match s {
            Stmt::Local(l) => {
                self.tokens.push(NormToken::Let);
                self.tokens.push(NormToken::Ident);
                if let Some(init) = &l.init {
                    self.tokens.push(NormToken::Assign);
                    self.visit_expr(&init.expr);
                    if let Some((_, div)) = &init.diverge {
                        self.tokens.push(NormToken::Else);
                        self.visit_expr(div);
                    }
                }
            }
            _ => visit::visit_stmt(self, s),
        }
    }

    fn visit_expr(&mut self, e: &'ast Expr) {
        match e {
            Expr::If(i) => {
                self.tokens.push(NormToken::If);
                self.visit_expr(&i.cond);
                self.visit_block(&i.then_branch);
                if let Some((_, else_expr)) = &i.else_branch {
                    self.tokens.push(NormToken::Else);
                    self.visit_expr(else_expr);
                }
            }
            Expr::ForLoop(f) => {
                self.tokens.push(NormToken::For);
                self.tokens.push(NormToken::Ident);
                self.visit_expr(&f.expr);
                self.visit_block(&f.body);
            }
            Expr::While(w) => {
                self.tokens.push(NormToken::While);
                self.visit_expr(&w.cond);
                self.visit_block(&w.body);
            }
            Expr::Loop(l) => {
                self.tokens.push(NormToken::Loop);
                self.visit_block(&l.body);
            }
            Expr::Match(m) => {
                self.tokens.push(NormToken::Match);
                self.visit_expr(&m.expr);
                self.tokens.push(NormToken::BlockOpen);
                for arm in &m.arms {
                    self.tokens.push(NormToken::Case);
                    self.tokens.push(NormToken::Ident);
                    if let syn::Pat::Guard(pg) = &arm.pat {
                        self.tokens.push(NormToken::If);
                        self.visit_expr(&pg.guard);
                    }
                    self.visit_expr(&arm.body);
                    self.tokens.push(NormToken::Comma);
                }
                self.tokens.push(NormToken::BlockClose);
            }
            Expr::Return(r) => {
                self.tokens.push(NormToken::Return);
                if let Some(v) = &r.expr {
                    self.visit_expr(v);
                }
            }
            Expr::Break(b) => {
                self.tokens.push(NormToken::Break);
                if let Some(v) = &b.expr {
                    self.visit_expr(v);
                }
            }
            Expr::Continue(_) => self.tokens.push(NormToken::Continue),
            Expr::Try(t) => {
                self.visit_expr(&t.expr);
                self.tokens.push(NormToken::Question);
            }
            Expr::Await(a) => {
                self.visit_expr(&a.base);
                self.tokens.push(NormToken::Await);
            }
            Expr::Assign(a) => {
                self.visit_expr(&a.left);
                self.tokens.push(NormToken::Assign);
                self.visit_expr(&a.right);
            }
            Expr::Binary(b) => {
                self.visit_expr(&b.left);
                self.tokens.push(map_binop(&b.op));
                self.visit_expr(&b.right);
            }
            Expr::Unary(u) => {
                if !matches!(u.op, UnOp::Deref(_)) {
                    self.tokens.push(NormToken::UnOp);
                }
                self.visit_expr(&u.expr);
            }
            Expr::Call(c) => {
                if let Expr::Path(p) = c.func.as_ref() {
                    if let Some(seg) = p.path.segments.last() {
                        self.calls.push(seg.ident.to_string());
                    }
                }
                self.visit_expr(&c.func);
                self.tokens.push(NormToken::Call);
                for arg in &c.args {
                    self.visit_expr(arg);
                    self.tokens.push(NormToken::Comma);
                }
            }
            Expr::MethodCall(mc) => {
                self.calls.push(mc.method.to_string());
                self.visit_expr(&mc.receiver);
                self.tokens.push(NormToken::Member);
                self.tokens.push(NormToken::Call);
                for arg in &mc.args {
                    self.visit_expr(arg);
                    self.tokens.push(NormToken::Comma);
                }
            }
            Expr::Field(f) => {
                self.visit_expr(&f.base);
                self.tokens.push(NormToken::Member);
                self.tokens.push(NormToken::Ident);
            }
            Expr::Index(ix) => {
                self.visit_expr(&ix.expr);
                self.tokens.push(NormToken::Index);
                self.visit_expr(&ix.index);
            }
            Expr::Closure(cl) => {
                self.tokens.push(NormToken::Lambda);
                self.visit_expr(&cl.body);
            }
            Expr::Struct(st) => {
                self.tokens.push(NormToken::StructLit);
                for fv in &st.fields {
                    self.tokens.push(NormToken::Ident);
                    self.visit_expr(&fv.expr);
                    self.tokens.push(NormToken::Comma);
                }
            }
            Expr::Array(arr) => {
                self.tokens.push(NormToken::ArrayLit);
                for el in &arr.elems {
                    self.visit_expr(el);
                    self.tokens.push(NormToken::Comma);
                }
            }
            Expr::Lit(l) => self.tokens.push(match l.lit {
                Lit::Str(_) | Lit::CStr(_) | Lit::ByteStr(_) | Lit::Char(_) | Lit::Byte(_) => {
                    NormToken::LitStr
                }
                Lit::Int(_) | Lit::Float(_) => NormToken::LitNum,
                Lit::Bool(_) => NormToken::LitBool,
                _ => NormToken::Ident,
            }),
            Expr::Path(_) => self.tokens.push(NormToken::Ident),
            _ => visit::visit_expr(self, e),
        }
    }
}

fn map_binop(op: &BinOp) -> NormToken {
    match op {
        BinOp::Add(_) | BinOp::AddAssign(_) => NormToken::BinAdd,
        BinOp::Sub(_) | BinOp::SubAssign(_) => NormToken::BinSub,
        BinOp::Mul(_) | BinOp::MulAssign(_) => NormToken::BinMul,
        BinOp::Div(_) | BinOp::DivAssign(_) => NormToken::BinDiv,
        BinOp::Rem(_) | BinOp::RemAssign(_) => NormToken::BinMod,
        BinOp::Eq(_) => NormToken::BinEq,
        BinOp::Ne(_) => NormToken::BinNe,
        BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => NormToken::BinOrd,
        BinOp::And(_) | BinOp::Or(_) => NormToken::BinLogic,
        _ => NormToken::BinBit,
    }
}
