use super::scanner_cs_proj::parse_xml_start_tags;
use crate::schema::{
    normalize_ref_idents, normalize_rel_path, strip_utf8_bom, ModuleDecl, ScanError, ScanResult,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn scan_axaml_source(rel_path: &str, source: &str) -> Result<ScanResult, ScanError> {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(source);

    let tags = parse_xml_start_tags(clean);
    let mut ns_map: BTreeMap<String, String> = BTreeMap::new();
    for tag in &tags {
        for (k, v) in &tag.attrs {
            if k == "xmlns" {
                if let Some(ns) = extract_axaml_namespace(v) {
                    ns_map.insert(String::new(), ns);
                }
            } else if let Some(prefix) = k.strip_prefix("xmlns:") {
                if let Some(ns) = extract_axaml_namespace(v) {
                    ns_map.insert(prefix.to_string(), ns);
                }
            }
        }
    }

    let mut imports = BTreeSet::new();
    let mut modules = BTreeSet::new();
    let mut refs = BTreeSet::new();

    let file_data_type = tags.iter().find_map(|tag| {
        tag.attrs.iter().find_map(|(k, v)| {
            if k == "x:DataType" || k == "DataType" {
                extract_simple_data_type(v)
            } else {
                None
            }
        })
    });

    for tag in &tags {
        resolve_tag_name(&tag.name, &ns_map, &mut imports);
        let tag_data_type = tag
            .attrs
            .iter()
            .find_map(|(k, v)| {
                if k == "x:DataType" || k == "DataType" {
                    extract_simple_data_type(v)
                } else {
                    None
                }
            })
            .or_else(|| file_data_type.clone());
        for (k, v) in &tag.attrs {
            if k == "x:Class" {
                let cls = clean_type_token(v);
                if !cls.is_empty() {
                    imports.insert(format!("ref::{cls}"));
                    modules.insert(ModuleDecl {
                        name: cls,
                        is_pub: false,
                        path_attr: Some("axaml_class".to_string()),
                    });
                }
            } else if k == "x:DataType" || k == "DataType" {
                let trimmed = v.trim();
                if !trimmed.starts_with('{') {
                    resolve_type_ref(trimmed, &ns_map, &mut imports);
                }
            } else if let Some((prefix, rest)) = k.split_once(':') {
                if let Some((owner, _)) = rest.split_once('.') {
                    if let Some(ns) = ns_map.get(prefix) {
                        let ty = clean_type_token(owner);
                        if !ty.is_empty() {
                            imports.insert(format!("ref::{ns}.{ty}"));
                        }
                    }
                }
            }
            scan_markup_extensions(v, &ns_map, &mut imports, &mut refs);
            let props = scan_binding_refs(v, &mut refs);
            if let Some(dt) = &tag_data_type {
                for prop in props {
                    imports.insert(format!("axaml_binding::{dt}::{prop}"));
                }
            }
        }
    }

    for imp in &imports {
        if let Some(q) = imp.strip_prefix("ref::") {
            if let Some(last) = q.rsplit('.').next() {
                refs.insert(last.to_string());
            }
        } else if let Some(ty) = imp.strip_prefix("type::") {
            refs.insert(ty.to_string());
        }
    }

    Ok(ScanResult {
        path: norm_path,
        language: "axaml".to_string(),
        imports: imports.into_iter().collect(),
        reexports: Vec::new(),
        modules: modules.into_iter().collect(),
        symbols: Vec::new(),
        contracts: Vec::new(),
        functions: Vec::new(),
        refs: normalize_ref_idents(refs),
        state_signals: Vec::new(),
        ignored_test_items: 0,
    })
}

fn extract_axaml_namespace(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("using:")
        .or_else(|| trimmed.strip_prefix("clr-namespace:"))?;
    let ns = rest.split(';').next().unwrap_or("").trim();
    (!ns.is_empty()).then(|| ns.to_string())
}

fn resolve_tag_name(name: &str, ns_map: &BTreeMap<String, String>, imports: &mut BTreeSet<String>) {
    if let Some((prefix, local)) = name.split_once(':') {
        if let Some(ns) = ns_map.get(prefix) {
            let ty = clean_type_token(local.split('.').next().unwrap_or(local));
            if !ty.is_empty() {
                imports.insert(format!("ref::{ns}.{ty}"));
            }
        }
    } else if let Some(ns) = ns_map.get("") {
        let ty = clean_type_token(name.split('.').next().unwrap_or(name));
        if !ty.is_empty() {
            imports.insert(format!("ref::{ns}.{ty}"));
        }
    }
}

fn resolve_type_ref(expr: &str, ns_map: &BTreeMap<String, String>, imports: &mut BTreeSet<String>) {
    let token = clean_type_token(expr);
    if token.is_empty() {
        return;
    }
    if let Some((prefix, ty)) = token.split_once(':') {
        if let Some(ns) = ns_map.get(prefix) {
            let ty_clean = clean_type_token(ty);
            if !ty_clean.is_empty() {
                imports.insert(format!("ref::{ns}.{ty_clean}"));
            }
        }
    } else if let Some(ns) = ns_map.get("") {
        imports.insert(format!("ref::{ns}.{token}"));
    } else if token.contains('.') {
        imports.insert(format!("ref::{token}"));
    } else {
        imports.insert(format!("type::{token}"));
    }
}

fn scan_markup_extensions(
    val: &str,
    ns_map: &BTreeMap<String, String>,
    imports: &mut BTreeSet<String>,
    refs: &mut BTreeSet<String>,
) {
    for (marker, is_static) in [("{x:Type", false), ("{x:Static", true)] {
        let mut search_from = 0usize;
        while let Some(rel) = val[search_from..].find(marker) {
            let start = search_from + rel + marker.len();
            if !val[start..].starts_with(char::is_whitespace) {
                search_from = start;
                continue;
            }
            let after_ws = val[start..].trim_start();
            if after_ws.is_empty() {
                break;
            }
            let expr = after_ws
                .split(['}', ','])
                .next()
                .unwrap_or("")
                .trim();
            if is_static {
                if let Some((prefix, rest)) = expr.split_once(':') {
                    let owner = clean_type_token(rest.split('.').next().unwrap_or(rest));
                    if let Some(ns) = ns_map.get(prefix) {
                        if !owner.is_empty() {
                            imports.insert(format!("ref::{ns}.{owner}"));
                        }
                    }
                    if let Some((_, member)) = rest.split_once('.') {
                        let mem_clean = clean_type_token(member);
                        if !mem_clean.is_empty() {
                            refs.insert(mem_clean);
                        }
                    }
                } else {
                    let owner = clean_type_token(expr.split('.').next().unwrap_or(expr));
                    if !owner.is_empty() {
                        imports.insert(format!("type::{owner}"));
                    }
                    if let Some((_, member)) = expr.split_once('.') {
                        let mem_clean = clean_type_token(member);
                        if !mem_clean.is_empty() {
                            refs.insert(mem_clean);
                        }
                    }
                }
            } else {
                resolve_type_ref(expr, ns_map, imports);
            }
            search_from = start;
        }
    }
}

fn scan_binding_refs(val: &str, refs: &mut BTreeSet<String>) -> Vec<String> {
    let mut found = Vec::new();
    for marker in ["{Binding", "{CompiledBinding", "{ReflectionBinding"] {
        let mut search_from = 0usize;
        while let Some(rel) = val[search_from..].find(marker) {
            let start = search_from + rel + marker.len();
            let after = &val[start..];
            if !after.starts_with(char::is_whitespace) && !after.starts_with('}') {
                search_from = start;
                continue;
            }
            let inner = after.trim_start().split('}').next().unwrap_or("");
            let first_clause = inner.split(',').next().unwrap_or("").trim();
            let raw_path = if let Some(rhs) = first_clause.strip_prefix("Path=") {
                rhs.trim()
            } else if first_clause.contains('=') {
                ""
            } else {
                first_clause
            };
            let prop = raw_path
                .trim_start_matches('^')
                .split(['.', '[', ' ', '\t'])
                .next()
                .unwrap_or("")
                .trim();
            if !prop.is_empty()
                && !matches!(prop, "Path" | "Mode" | "Source" | "RelativeSource" | "ElementName")
                && prop.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                refs.insert(prop.to_string());
                found.push(prop.to_string());
            }
            search_from = start;
        }
    }
    found
}

fn extract_simple_data_type(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('{') {
        return None;
    }
    let token = clean_type_token(trimmed);
    let after_colon = token.split_once(':').map(|(_, ty)| ty).unwrap_or(&token);
    let simple = after_colon.rsplit('.').next().unwrap_or(after_colon).trim();
    (!simple.is_empty() && simple.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .then(|| simple.to_string())
}

fn clean_type_token(raw: &str) -> String {
    let trimmed = raw.trim();
    let end = trimmed
        .find(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '{' | '}' | ','))
        .unwrap_or(trimmed.len());
    trimmed[..end].trim().to_string()
}
