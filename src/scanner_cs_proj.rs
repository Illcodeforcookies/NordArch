use crate::schema::{normalize_rel_path, strip_utf8_bom};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsProjInfo {
    pub path: String,
    pub dir: String,
    pub global_usings: Vec<String>,
    pub removed_usings: Vec<String>,
    pub project_refs: Vec<String>,
}

#[derive(Debug, Clone)]
pub(super) struct XmlStartTag {
    pub(super) name: String,
    pub(super) attrs: Vec<(String, String)>,
}

pub fn parse_csproj_usings(rel_path: &str, xml: &str) -> CsProjInfo {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(xml);
    let dir = match norm_path.rsplit_once('/') {
        Some((d, _)) if !d.is_empty() => d.to_string(),
        _ => ".".to_string(),
    };

    let mut global_usings = BTreeSet::new();
    let mut removed_usings = BTreeSet::new();
    let mut project_refs = BTreeSet::new();

    for tag in parse_xml_start_tags(clean) {
        let local_name = tag.name.rsplit(':').next().unwrap_or(&tag.name);
        if local_name.eq_ignore_ascii_case("ProjectReference") {
            if let Some(inc_val) = find_attr_ci(&tag.attrs, "Include") {
                for item in inc_val.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    if let Some(resolved) = resolve_rel_path(&dir, item) {
                        project_refs.insert(resolved);
                    }
                }
            }
            continue;
        }
        if !local_name.eq_ignore_ascii_case("Using") {
            continue;
        }
        let include = find_attr_ci(&tag.attrs, "Include");
        let remove = find_attr_ci(&tag.attrs, "Remove");
        let alias = find_attr_ci(&tag.attrs, "Alias")
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let is_static = find_attr_ci(&tag.attrs, "Static")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"));

        if let Some(inc_val) = include {
            for item in inc_val.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                if let Some(al) = alias {
                    global_usings.insert(format!("csproj_alias::{al}={item}"));
                } else if is_static {
                    global_usings.insert(format!("csproj_static::{item}"));
                } else {
                    global_usings.insert(format!("csproj_using::{item}"));
                }
            }
        }
        if let Some(rem_val) = remove {
            for item in rem_val.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                removed_usings.insert(item.to_string());
            }
        }
    }

    CsProjInfo {
        path: norm_path,
        dir,
        global_usings: global_usings.into_iter().collect(),
        removed_usings: removed_usings.into_iter().collect(),
        project_refs: project_refs.into_iter().collect(),
    }
}

pub(super) fn resolve_rel_path(base_dir: &str, raw_ref: &str) -> Option<String> {
    let trimmed = raw_ref.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains("$(")
    {
        return None;
    }
    if trimmed.as_bytes().get(1) == Some(&b':') {
        return None;
    }

    let mut stack: Vec<&str> = Vec::new();
    if !base_dir.is_empty() && base_dir != "." {
        for seg in base_dir.split('/').filter(|s| !s.is_empty() && *s != ".") {
            stack.push(seg);
        }
    }

    for seg in trimmed.split(['/', '\\']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            stack.pop()?;
            continue;
        }
        stack.push(seg);
    }

    if stack.is_empty() {
        return None;
    }
    Some(normalize_rel_path(&stack.join("/")))
}

fn find_attr_ci<'a>(attrs: &'a [(String, String)], target: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(target))
        .map(|(_, v)| v.as_str())
}

pub(super) fn parse_xml_start_tags(src: &str) -> Vec<XmlStartTag> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut tags = Vec::new();
    let mut i = 0usize;

    while i < len {
        let Some(rel_lt) = src[i..].find('<') else {
            break;
        };
        i += rel_lt;
        let rest = &src[i..];

        if let Some(comment_body) = rest.strip_prefix("<!--") {
            if let Some(end) = comment_body.find("-->") {
                i += 4 + end + 3;
            } else {
                break;
            }
            continue;
        }
        if let Some(cdata_body) = rest.strip_prefix("<![CDATA[") {
            if let Some(end) = cdata_body.find("]]>") {
                i += 9 + end + 3;
            } else {
                break;
            }
            continue;
        }
        if let Some(pi_body) = rest.strip_prefix("<?") {
            if let Some(end) = pi_body.find("?>") {
                i += 2 + end + 2;
            } else {
                break;
            }
            continue;
        }
        if rest.starts_with("</") || rest.starts_with("<!") {
            if let Some(end) = rest[2..].find('>') {
                i += 2 + end + 1;
            } else {
                break;
            }
            continue;
        }

        let mut p = i + 1;
        p = skip_ws(bytes, p);
        let name_start = p;
        while p < len && !bytes[p].is_ascii_whitespace() && bytes[p] != b'>' && bytes[p] != b'/' {
            p += 1;
        }
        if p == name_start {
            i += 1;
            continue;
        }
        let tag_name = src[name_start..p].to_string();
        let mut attrs = Vec::new();

        while p < len {
            p = skip_ws(bytes, p);
            if p >= len {
                break;
            }
            if bytes[p] == b'>' {
                p += 1;
                break;
            }
            if bytes[p] == b'/' {
                p += 1;
                if p < len && bytes[p] == b'>' {
                    p += 1;
                    break;
                }
                continue;
            }
            let attr_start = p;
            while p < len
                && !bytes[p].is_ascii_whitespace()
                && bytes[p] != b'='
                && bytes[p] != b'>'
                && bytes[p] != b'/'
            {
                p += 1;
            }
            let attr_name = &src[attr_start..p];
            p = skip_ws(bytes, p);
            if p < len && bytes[p] == b'=' {
                p = skip_ws(bytes, p + 1);
                if p < len && (bytes[p] == b'"' || bytes[p] == b'\'') {
                    let quote = bytes[p];
                    p += 1;
                    let val_start = p;
                    while p < len && bytes[p] != quote {
                        p += 1;
                    }
                    let val = &src[val_start..p];
                    if p < len {
                        p += 1;
                    }
                    if !attr_name.is_empty() {
                        attrs.push((attr_name.to_string(), val.to_string()));
                    }
                } else {
                    let val_start = p;
                    while p < len && !bytes[p].is_ascii_whitespace() && bytes[p] != b'>' && bytes[p] != b'/' {
                        p += 1;
                    }
                    if !attr_name.is_empty() {
                        attrs.push((attr_name.to_string(), src[val_start..p].to_string()));
                    }
                }
            } else if attr_start == p {
                p += 1;
            }
        }

        tags.push(XmlStartTag {
            name: tag_name,
            attrs,
        });
        i = p;
    }

    tags
}

fn skip_ws(bytes: &[u8], mut p: usize) -> usize {
    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
        p += 1;
    }
    p
}
