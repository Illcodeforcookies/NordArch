use super::scanner_rs_attrs::{impl_item_attrs, is_test_only_attrs, item_attrs, trait_item_attrs};
use crate::schema::{
    extract_first_doc_line, normalize_signature, sort_contracts, ContractItem, ContractKind,
    ContractMember, LineIndex,
};
use proc_macro2::Span;
use std::collections::BTreeMap;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, ExprLit, Fields, ImplItem, Item, Lit, Meta, TraitItem, Type, Visibility};

pub(super) fn extract_rs_contracts(source: &str, file: &syn::File) -> Vec<ContractItem> {
    if is_test_only_attrs(&file.attrs) {
        return Vec::new();
    }
    let index = LineIndex::from_source(source);
    let mut items = Vec::new();
    let mut impl_groups: BTreeMap<String, (usize, Vec<ContractMember>)> = BTreeMap::new();

    for item in &file.items {
        if let Some(attrs) = item_attrs(item) {
            if is_test_only_attrs(attrs) {
                continue;
            }
        }
        match item {
            Item::Fn(f) if is_pub(&f.vis) => {
                items.push(ContractItem {
                    name: f.sig.ident.to_string(),
                    kind: ContractKind::Function,
                    line: f.vis.span().start().line,
                    signature: span_sig(&index, f.vis.span(), f.sig.span(), || {
                        format!("pub fn {}", f.sig.ident)
                    }),
                    doc: extract_syn_doc(&f.attrs),
                    members: Vec::new(),
                });
            }
            Item::Struct(s) if is_pub(&s.vis) => {
                let header_end = match &s.fields {
                    Fields::Named(n) => n.brace_token.span.open(),
                    Fields::Unnamed(u) => u.paren_token.span.close(),
                    Fields::Unit => s.semi_token.map(|t| t.span).unwrap_or_else(|| s.ident.span()),
                };
                let mut members = Vec::new();
                if let Fields::Named(named) = &s.fields {
                    for field in &named.named {
                        if is_test_only_attrs(&field.attrs) || !is_pub(&field.vis) {
                            continue;
                        }
                        if let Some(ident) = &field.ident {
                            members.push(ContractMember {
                                name: ident.to_string(),
                                kind: ContractKind::Field,
                                line: field.vis.span().start().line,
                                signature: span_sig(&index, field.vis.span(), field.ty.span(), || {
                                    format!("pub {ident}")
                                }),
                                doc: extract_syn_doc(&field.attrs),
                            });
                        }
                    }
                }
                items.push(ContractItem {
                    name: s.ident.to_string(),
                    kind: ContractKind::Struct,
                    line: s.vis.span().start().line,
                    signature: span_sig(&index, s.vis.span(), header_end, || {
                        format!("pub struct {}", s.ident)
                    }),
                    doc: extract_syn_doc(&s.attrs),
                    members,
                });
            }
            Item::Enum(e) if is_pub(&e.vis) => {
                let members: Vec<ContractMember> = e
                    .variants
                    .iter()
                    .filter(|v| !is_test_only_attrs(&v.attrs))
                    .map(|v| ContractMember {
                        name: v.ident.to_string(),
                        kind: ContractKind::Const,
                        line: v.ident.span().start().line,
                        signature: span_sig(&index, v.ident.span(), v.span(), || {
                            v.ident.to_string()
                        }),
                        doc: extract_syn_doc(&v.attrs),
                    })
                    .collect();
                items.push(ContractItem {
                    name: e.ident.to_string(),
                    kind: ContractKind::Enum,
                    line: e.vis.span().start().line,
                    signature: span_sig(&index, e.vis.span(), e.brace_token.span.open(), || {
                        format!("pub enum {}", e.ident)
                    }),
                    doc: extract_syn_doc(&e.attrs),
                    members,
                });
            }
            Item::Trait(t) if is_pub(&t.vis) => {
                let mut members = Vec::new();
                for ti in &t.items {
                    if trait_item_attrs(ti).is_some_and(is_test_only_attrs) {
                        continue;
                    }
                    match ti {
                        TraitItem::Fn(m) => members.push(ContractMember {
                            name: m.sig.ident.to_string(),
                            kind: ContractKind::Method,
                            line: m.sig.span().start().line,
                            signature: span_sig(&index, m.sig.span(), m.sig.span(), || {
                                format!("fn {}", m.sig.ident)
                            }),
                            doc: extract_syn_doc(&m.attrs),
                        }),
                        TraitItem::Type(ty) => members.push(ContractMember {
                            name: ty.ident.to_string(),
                            kind: ContractKind::Type,
                            line: ty.type_token.span.start().line,
                            signature: span_sig(&index, ty.type_token.span(), ty.semi_token.span, || {
                                format!("type {}", ty.ident)
                            }),
                            doc: extract_syn_doc(&ty.attrs),
                        }),
                        TraitItem::Const(c) => members.push(ContractMember {
                            name: c.ident.to_string(),
                            kind: ContractKind::Const,
                            line: c.const_token.span.start().line,
                            signature: span_sig(&index, c.const_token.span(), c.semi_token.span, || {
                                format!("const {}", c.ident)
                            }),
                            doc: extract_syn_doc(&c.attrs),
                        }),
                        _ => {}
                    }
                }
                items.push(ContractItem {
                    name: t.ident.to_string(),
                    kind: ContractKind::Trait,
                    line: t.vis.span().start().line,
                    signature: span_sig(&index, t.vis.span(), t.brace_token.span.open(), || {
                        format!("pub trait {}", t.ident)
                    }),
                    doc: extract_syn_doc(&t.attrs),
                    members,
                });
            }
            Item::Type(t) if is_pub(&t.vis) => {
                items.push(ContractItem {
                    name: t.ident.to_string(),
                    kind: ContractKind::Type,
                    line: t.vis.span().start().line,
                    signature: span_sig(&index, t.vis.span(), t.semi_token.span, || {
                        format!("pub type {}", t.ident)
                    }),
                    doc: extract_syn_doc(&t.attrs),
                    members: Vec::new(),
                });
            }
            Item::Const(c) if is_pub(&c.vis) => {
                items.push(ContractItem {
                    name: c.ident.to_string(),
                    kind: ContractKind::Const,
                    line: c.vis.span().start().line,
                    signature: span_sig(&index, c.vis.span(), c.semi_token.span, || {
                        format!("pub const {}", c.ident)
                    }),
                    doc: extract_syn_doc(&c.attrs),
                    members: Vec::new(),
                });
            }
            Item::Static(s) if is_pub(&s.vis) => {
                items.push(ContractItem {
                    name: s.ident.to_string(),
                    kind: ContractKind::Const,
                    line: s.vis.span().start().line,
                    signature: span_sig(&index, s.vis.span(), s.semi_token.span, || {
                        format!("pub static {}", s.ident)
                    }),
                    doc: extract_syn_doc(&s.attrs),
                    members: Vec::new(),
                });
            }
            Item::Impl(imp) if imp.trait_.is_none() => {
                if let Some(ty_name) = impl_self_type_name(&imp.self_ty) {
                    let impl_line = imp.impl_token.span.start().line;
                    let entry = impl_groups
                        .entry(ty_name)
                        .or_insert_with(|| (impl_line, Vec::new()));
                    for ii in &imp.items {
                        if impl_item_attrs(ii).is_some_and(is_test_only_attrs) {
                            continue;
                        }
                        match ii {
                            ImplItem::Fn(m) if is_pub(&m.vis) => entry.1.push(ContractMember {
                                name: m.sig.ident.to_string(),
                                kind: ContractKind::Method,
                                line: m.vis.span().start().line,
                                signature: span_sig(&index, m.vis.span(), m.sig.span(), || {
                                    format!("pub fn {}", m.sig.ident)
                                }),
                                doc: extract_syn_doc(&m.attrs),
                            }),
                            ImplItem::Const(c) if is_pub(&c.vis) => entry.1.push(ContractMember {
                                name: c.ident.to_string(),
                                kind: ContractKind::Const,
                                line: c.vis.span().start().line,
                                signature: span_sig(&index, c.vis.span(), c.semi_token.span, || {
                                    format!("pub const {}", c.ident)
                                }),
                                doc: extract_syn_doc(&c.attrs),
                            }),
                            ImplItem::Type(t) if is_pub(&t.vis) => entry.1.push(ContractMember {
                                name: t.ident.to_string(),
                                kind: ContractKind::Type,
                                line: t.vis.span().start().line,
                                signature: span_sig(&index, t.vis.span(), t.semi_token.span, || {
                                    format!("pub type {}", t.ident)
                                }),
                                doc: extract_syn_doc(&t.attrs),
                            }),
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }

    for (ty_name, (impl_line, members)) in impl_groups {
        if members.is_empty() {
            continue;
        }
        if let Some(target) = items.iter_mut().find(|it| it.name == ty_name) {
            target.members.extend(members);
        } else {
            items.push(ContractItem {
                name: ty_name.clone(),
                kind: ContractKind::Struct,
                line: impl_line,
                signature: format!("impl {ty_name}"),
                doc: None,
                members,
            });
        }
    }

    sort_contracts(&mut items);
    items
}

fn is_pub(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn impl_self_type_name(ty: &Type) -> Option<String> {
    if let Type::Path(tp) = ty {
        tp.path.segments.last().map(|s| s.ident.to_string())
    } else {
        None
    }
}

fn span_sig<F: FnOnce() -> String>(
    index: &LineIndex<'_>,
    start: Span,
    end: Span,
    fallback: F,
) -> String {
    let s = start.start();
    let e = end.end();
    index
        .slice_span(s.line, s.column, e.line, e.column)
        .map(|raw| normalize_signature(raw, 160))
        .filter(|sig| !sig.is_empty())
        .unwrap_or_else(fallback)
}

fn extract_syn_doc(attrs: &[Attribute]) -> Option<String> {
    let mut lines = Vec::new();
    for attr in attrs {
        if !attr.path().is_ident("doc") {
            continue;
        }
        if let Meta::NameValue(nv) = &attr.meta {
            if let Expr::Lit(ExprLit {
                lit: Lit::Str(lit_str),
                ..
            }) = &nv.value
            {
                lines.push(lit_str.value());
            }
        }
    }
    if lines.is_empty() {
        return None;
    }
    extract_first_doc_line(&lines.join("\n"))
}
