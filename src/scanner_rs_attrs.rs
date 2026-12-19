use crate::schema::normalize_rel_path;
use syn::meta::ParseNestedMeta;
use syn::{Attribute, Expr, ExprLit, Item, Lit, Meta};

pub(super) fn extract_path_attr(attrs: &[Attribute]) -> Option<String> {
    for attr in attrs {
        if !attr.path().is_ident("path") {
            continue;
        }
        if let Meta::NameValue(nv) = &attr.meta {
            if let Expr::Lit(ExprLit {
                lit: Lit::Str(lit_str),
                ..
            }) = &nv.value
            {
                return Some(normalize_rel_path(&lit_str.value()));
            }
        }
    }
    None
}

pub(super) fn is_test_only_attrs(attrs: &[Attribute]) -> bool {
    for attr in attrs {
        if let Some(last) = attr.path().segments.last() {
            if last.ident == "test" {
                return true;
            }
        }
        if attr.path().is_ident("cfg") && cfg_attr_requires_test(attr).unwrap_or(false) {
            return true;
        }
    }
    false
}

fn cfg_attr_requires_test(attr: &Attribute) -> syn::Result<bool> {
    let mut requires_test = false;
    attr.parse_nested_meta(|meta| {
        if cfg_meta_requires_test(&meta)? {
            requires_test = true;
        }
        Ok(())
    })?;
    Ok(requires_test)
}

fn cfg_meta_requires_test(meta: &ParseNestedMeta<'_>) -> syn::Result<bool> {
    if meta.path.is_ident("test") {
        return Ok(true);
    }
    if meta.path.is_ident("not") {
        // #[cfg(not(test))] är produktionskod — konsumera hela parentesen så yttre all(...) fortsätter.
        meta.parse_nested_meta(consume_any_meta)?;
        return Ok(false);
    }
    if meta.path.is_ident("all") {
        let mut any_test = false;
        meta.parse_nested_meta(|nested| {
            if cfg_meta_requires_test(&nested)? {
                any_test = true;
            }
            Ok(())
        })?;
        return Ok(any_test);
    }
    if meta.path.is_ident("any") {
        let mut total = 0usize;
        let mut test_count = 0usize;
        meta.parse_nested_meta(|nested| {
            total += 1;
            if cfg_meta_requires_test(&nested)? {
                test_count += 1;
            }
            Ok(())
        })?;
        return Ok(total > 0 && total == test_count);
    }
    consume_meta_tail(meta)?;
    Ok(false)
}

fn consume_any_meta(meta: ParseNestedMeta<'_>) -> syn::Result<()> {
    consume_meta_tail(&meta)
}

fn consume_meta_tail(meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(syn::Token![=]) {
        let val = meta.value()?;
        let _: Expr = val.parse()?;
    } else if meta.input.peek(syn::token::Paren) {
        meta.parse_nested_meta(consume_any_meta)?;
    }
    Ok(())
}

pub(super) fn item_attrs(item: &Item) -> Option<&[Attribute]> {
    match item {
        Item::Const(i) => Some(&i.attrs),
        Item::Enum(i) => Some(&i.attrs),
        Item::ExternCrate(i) => Some(&i.attrs),
        Item::Fn(i) => Some(&i.attrs),
        Item::ForeignMod(i) => Some(&i.attrs),
        Item::Impl(i) => Some(&i.attrs),
        Item::Macro(i) => Some(&i.attrs),
        Item::Mod(i) => Some(&i.attrs),
        Item::Static(i) => Some(&i.attrs),
        Item::Struct(i) => Some(&i.attrs),
        Item::Trait(i) => Some(&i.attrs),
        Item::TraitAlias(i) => Some(&i.attrs),
        Item::Type(i) => Some(&i.attrs),
        Item::Union(i) => Some(&i.attrs),
        Item::Use(i) => Some(&i.attrs),
        _ => None,
    }
}

pub(super) fn impl_item_attrs(item: &syn::ImplItem) -> Option<&[Attribute]> {
    match item {
        syn::ImplItem::Const(i) => Some(&i.attrs),
        syn::ImplItem::Fn(i) => Some(&i.attrs),
        syn::ImplItem::Type(i) => Some(&i.attrs),
        syn::ImplItem::Macro(i) => Some(&i.attrs),
        _ => None,
    }
}

pub(super) fn trait_item_attrs(item: &syn::TraitItem) -> Option<&[Attribute]> {
    match item {
        syn::TraitItem::Const(i) => Some(&i.attrs),
        syn::TraitItem::Fn(i) => Some(&i.attrs),
        syn::TraitItem::Type(i) => Some(&i.attrs),
        syn::TraitItem::Macro(i) => Some(&i.attrs),
        _ => None,
    }
}

pub(super) fn stmt_attrs(stmt: &syn::Stmt) -> Option<&[Attribute]> {
    match stmt {
        syn::Stmt::Local(l) => Some(&l.attrs),
        syn::Stmt::Macro(m) => Some(&m.attrs),
        syn::Stmt::Expr(e, _) => expr_attrs(e),
        syn::Stmt::Item(_) => None,
    }
}

pub(super) fn expr_attrs(expr: &Expr) -> Option<&[Attribute]> {
    match expr {
        Expr::Array(e) => Some(&e.attrs),
        Expr::Assign(e) => Some(&e.attrs),
        Expr::Async(e) => Some(&e.attrs),
        Expr::Await(e) => Some(&e.attrs),
        Expr::Binary(e) => Some(&e.attrs),
        Expr::Block(e) => Some(&e.attrs),
        Expr::Break(e) => Some(&e.attrs),
        Expr::Call(e) => Some(&e.attrs),
        Expr::Cast(e) => Some(&e.attrs),
        Expr::Closure(e) => Some(&e.attrs),
        Expr::Const(e) => Some(&e.attrs),
        Expr::Continue(e) => Some(&e.attrs),
        Expr::Field(e) => Some(&e.attrs),
        Expr::ForLoop(e) => Some(&e.attrs),
        Expr::Group(e) => Some(&e.attrs),
        Expr::If(e) => Some(&e.attrs),
        Expr::Index(e) => Some(&e.attrs),
        Expr::Infer(e) => Some(&e.attrs),
        Expr::Let(e) => Some(&e.attrs),
        Expr::Lit(e) => Some(&e.attrs),
        Expr::Loop(e) => Some(&e.attrs),
        Expr::Macro(e) => Some(&e.attrs),
        Expr::Match(e) => Some(&e.attrs),
        Expr::MethodCall(e) => Some(&e.attrs),
        Expr::Paren(e) => Some(&e.attrs),
        Expr::Path(e) => Some(&e.attrs),
        Expr::Range(e) => Some(&e.attrs),
        Expr::RawAddr(e) => Some(&e.attrs),
        Expr::Reference(e) => Some(&e.attrs),
        Expr::Repeat(e) => Some(&e.attrs),
        Expr::Return(e) => Some(&e.attrs),
        Expr::Struct(e) => Some(&e.attrs),
        Expr::Try(e) => Some(&e.attrs),
        Expr::TryBlock(e) => Some(&e.attrs),
        Expr::Tuple(e) => Some(&e.attrs),
        Expr::Unary(e) => Some(&e.attrs),
        Expr::Unsafe(e) => Some(&e.attrs),
        Expr::While(e) => Some(&e.attrs),
        Expr::Yield(e) => Some(&e.attrs),
        _ => None,
    }
}
