use super::scanner_cs_proj::resolve_rel_path;
use crate::schema::{normalize_rel_path, strip_utf8_bom};
use std::collections::BTreeMap;

const SOLUTION_FOLDER_TYPE_GUID: &str = "{2150E333-8FDC-42A3-9474-1A3956D46DE8}";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlnProject {
    pub name: String,
    pub path: String,
    pub dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlnInfo {
    pub path: String,
    pub name: String,
    pub projects: Vec<SlnProject>,
}

pub fn parse_sln_projects(rel_path: &str, content: &str) -> SlnInfo {
    let norm_path = normalize_rel_path(rel_path);
    let clean = strip_utf8_bom(content);
    let sln_dir = parent_dir(&norm_path);
    let sln_name = sln_stem(&norm_path);

    let mut projects_map: BTreeMap<(String, String), SlnProject> = BTreeMap::new();

    for raw_line in clean.lines() {
        let line = raw_line.trim();
        let Some((type_guid, name, proj_rel)) = parse_project_line(line) else {
            continue;
        };
        if type_guid.eq_ignore_ascii_case(SOLUTION_FOLDER_TYPE_GUID) {
            continue;
        }
        if !proj_rel.to_ascii_lowercase().ends_with(".csproj") {
            continue;
        }
        let Some(resolved_path) = resolve_rel_path(&sln_dir, proj_rel) else {
            continue;
        };
        let proj_dir = parent_dir(&resolved_path);
        let proj_name = name.trim().to_string();
        projects_map.insert(
            (resolved_path.clone(), proj_name.clone()),
            SlnProject {
                name: proj_name,
                path: resolved_path,
                dir: proj_dir,
            },
        );
    }

    SlnInfo {
        path: norm_path,
        name: sln_name,
        projects: projects_map.into_values().collect(),
    }
}

fn parse_project_line(line: &str) -> Option<(&str, &str, &str)> {
    let prefix = line.as_bytes().get(..8)?;
    if !prefix.eq_ignore_ascii_case(b"Project(") {
        return None;
    }
    let after_prefix = &line[8..];
    let (type_guid, rest) = extract_quoted(after_prefix)?;
    let rest = rest.trim_start().strip_prefix(')')?.trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let (name, rest) = extract_quoted(rest)?;
    let rest = rest.trim_start().strip_prefix(',')?.trim_start();
    let (proj_rel, rest) = extract_quoted(rest)?;
    let rest = rest.trim_start().strip_prefix(',')?.trim_start();
    let (_proj_guid, _) = extract_quoted(rest)?;
    Some((type_guid.trim(), name, proj_rel.trim()))
}

fn extract_quoted(s: &str) -> Option<(&str, &str)> {
    let trimmed = s.trim_start();
    let inner = trimmed.strip_prefix('"')?;
    let end = inner.find('"')?;
    Some((&inner[..end], &inner[end + 1..]))
}

fn parent_dir(norm_path: &str) -> String {
    match norm_path.rsplit_once('/') {
        Some((dir, _)) if !dir.is_empty() => dir.to_string(),
        _ => ".".to_string(),
    }
}

fn sln_stem(norm_path: &str) -> String {
    let file = norm_path.rsplit('/').next().unwrap_or(norm_path);
    let bytes = file.as_bytes();
    if bytes.len() > 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".sln") {
        file[..file.len() - 4].to_string()
    } else {
        file.to_string()
    }
}
