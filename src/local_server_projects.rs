use super::local_server_http::{
    is_allowed_origin, query_param, read_json_body, respond_error, respond_json, UiServerConfig,
};
use crate::schema::is_valid_theme_name;
use crate::storage::{
    canonical_clean_path, load_arch_spec_in_root, load_user_prefs, normalize_root_key,
    record_recent_project, save_user_prefs_atomic, RecentProject, UserPrefsSpec,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use tiny_http::Request;

#[derive(Deserialize)]
struct PrefsPatchBody {
    theme: Option<String>,
    lang: Option<String>,
}

#[derive(Deserialize)]
struct ProjectSwitchBody {
    root: String,
}

const MAX_BROWSE_ENTRIES: usize = 250;

#[derive(Serialize)]
struct BrowseDirEntry {
    name: String,
    path: String,
    has_arch: bool,
    project_name: Option<String>,
}

fn dir_fallback_name(dir: &Path) -> String {
    dir.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Project")
        .to_string()
}

fn resolve_dir_project_name(dir: &Path, arch: &Path) -> String {
    load_arch_spec_in_root(dir, arch)
        .map(|s| s.meta.project)
        .unwrap_or_else(|_| dir_fallback_name(dir))
}

fn is_skipped_browse_dir(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    matches!(
        name.to_ascii_lowercase().as_str(),
        "$recycle.bin"
            | "system volume information"
            | "node_modules"
            | "target"
            | "__pycache__"
            | "obj"
            | "bin"
    )
}

fn list_drive_roots() -> Vec<String> {
    #[cfg(windows)]
    {
        (b'A'..=b'Z')
            .map(|letter| format!("{}:\\", letter as char))
            .filter(|root| Path::new(root).is_dir())
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec!["/".to_string()]
    }
}

pub(super) fn handle_projects_browse_get(req: Request, raw_url: &str, config: &UiServerConfig) {
    if !is_allowed_origin(&req) {
        respond_error(req, 403, "Otillåten Origin-header för mappbläddring.");
        return;
    }
    let raw_path = query_param(raw_url, "path").unwrap_or_default();
    let canonical_current = canonical_clean_path(&config.project_root);
    let target_path = if raw_path.trim().is_empty() {
        canonical_current
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(canonical_current)
    } else {
        PathBuf::from(raw_path.trim())
    };
    if !target_path.is_dir() {
        respond_error(req, 400, &format!("Mappen finns inte: {}", target_path.display()));
        return;
    }
    let canon_dir = canonical_clean_path(&target_path);
    let read_dir = match std::fs::read_dir(&canon_dir) {
        Ok(rd) => rd,
        Err(e) => {
            respond_error(req, 400, &format!("Kunde inte läsa mappen: {e}"));
            return;
        }
    };
    let parent_path = canon_dir.parent().map(|p| p.to_string_lossy().to_string());
    let current_arch = canon_dir.join("docs").join("arch.json");
    let current_has_arch = current_arch.is_file();
    let current_project_name = if current_has_arch {
        load_arch_spec_in_root(&canon_dir, &current_arch)
            .ok()
            .map(|s| s.meta.project)
    } else {
        None
    };

    let mut entries: Vec<BrowseDirEntry> = Vec::new();
    for entry in read_dir.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if is_skipped_browse_dir(&name) {
            continue;
        }
        let arch = dir.join("docs").join("arch.json");
        let has_arch = arch.is_file();
        let canon_entry = canonical_clean_path(&dir);
        let project_name = if has_arch {
            Some(resolve_dir_project_name(&canon_entry, &arch))
        } else {
            None
        };
        entries.push(BrowseDirEntry {
            name,
            path: canon_entry.to_string_lossy().to_string(),
            has_arch,
            project_name,
        });
    }
    entries.sort_by(|a, b| {
        b.has_arch
            .cmp(&a.has_arch)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    let truncated = entries.len() > MAX_BROWSE_ENTRIES;
    entries.truncate(MAX_BROWSE_ENTRIES);

    let body = serde_json::json!({
        "current_path": canon_dir.to_string_lossy(),
        "parent_path": parent_path,
        "current_has_arch": current_has_arch,
        "current_project_name": current_project_name,
        "drives": list_drive_roots(),
        "truncated": truncated,
        "entries": entries,
    })
    .to_string();
    respond_json(req, 200, &body);
}

pub(super) fn handle_projects_get(req: Request, config: &UiServerConfig) {
    let canonical_current = canonical_clean_path(&config.project_root);
    let current_root = canonical_current.to_string_lossy().to_string();
    let current_project = load_arch_spec_in_root(&config.project_root, &config.arch_path)
        .map(|s| s.meta.project)
        .unwrap_or_else(|_| {
            canonical_current
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Project")
                .to_string()
        });

    let prefs = config
        .user_prefs_path
        .as_deref()
        .and_then(|p| load_user_prefs(p).ok())
        .unwrap_or_default();

    let mut projects: Vec<RecentProject> = Vec::new();
    let mut seen_keys = BTreeSet::new();

    let cur_key = normalize_root_key(&current_root);
    seen_keys.insert(cur_key);
    projects.push(RecentProject {
        name: current_project.clone(),
        root: current_root.clone(),
    });

    for entry in &prefs.recent_projects {
        let key = normalize_root_key(&entry.root);
        if !seen_keys.insert(key) {
            continue;
        }
        let p = Path::new(&entry.root);
        if p.join("docs").join("arch.json").is_file() {
            projects.push(entry.clone());
        }
    }

    if let Some(parent) = canonical_current.parent() {
        if let Ok(entries) = std::fs::read_dir(parent) {
            let mut sibling_dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            sibling_dirs.sort();
            for dir in sibling_dirs {
                let arch = dir.join("docs").join("arch.json");
                if !arch.is_file() {
                    continue;
                }
                let canon_dir = canonical_clean_path(&dir);
                let root_str = canon_dir.to_string_lossy().to_string();
                let key = normalize_root_key(&root_str);
                if !seen_keys.insert(key) {
                    continue;
                }
                let name = resolve_dir_project_name(&canon_dir, &arch);
                projects.push(RecentProject {
                    name,
                    root: root_str,
                });
            }
        }
    }

    let body = serde_json::json!({
        "current_root": current_root,
        "current_project": current_project,
        "read_only": !config.arch_write_enabled,
        "projects": projects,
        "prefs": {
            "theme": prefs.theme,
            "lang": prefs.lang,
        },
    })
    .to_string();
    respond_json(req, 200, &body);
}

pub(super) fn handle_prefs_post(req: Request, config: &UiServerConfig) {
    if !is_allowed_origin(&req) {
        respond_error(req, 403, "Otillåten Origin-header för lokal inställningssparning.");
        return;
    }
    let Some((req, bytes)) = read_json_body(req) else {
        return;
    };
    let patch: PrefsPatchBody = match serde_json::from_slice(&bytes) {
        Ok(p) => p,
        Err(e) => {
            respond_error(req, 400, &format!("Ogiltig inställnings-JSON: {e}"));
            return;
        }
    };

    if let Some(theme) = &patch.theme {
        if !is_valid_theme_name(theme) {
            respond_error(req, 400, &format!("Ogiltigt tema: '{theme}'."));
            return;
        }
    }
    if let Some(lang) = &patch.lang {
        if lang != "sv" && lang != "en" {
            respond_error(req, 400, &format!("Ogiltigt språk: '{lang}'."));
            return;
        }
    }

    let Some(prefs_path) = config.user_prefs_path.as_deref() else {
        respond_json(req, 200, r#"{"saved":false}"#);
        return;
    };

    let mut prefs: UserPrefsSpec = match load_user_prefs(prefs_path) {
        Ok(p) => p,
        Err(e) => {
            respond_error(req, 500, &e.to_string());
            return;
        }
    };
    if let Some(theme) = patch.theme {
        prefs.theme = Some(theme);
    }
    if let Some(lang) = patch.lang {
        prefs.lang = Some(lang);
    }

    match save_user_prefs_atomic(prefs_path, &prefs) {
        Ok(()) => {
            let body = serde_json::json!({
                "saved": true,
                "theme": prefs.theme,
                "lang": prefs.lang,
            })
            .to_string();
            respond_json(req, 200, &body);
        }
        Err(e) => respond_error(req, 500, &e.to_string()),
    }
}

pub(super) fn validate_switch_target(raw_root: &str) -> Result<(PathBuf, PathBuf, String), String> {
    let trimmed = raw_root.trim();
    if trimmed.is_empty() {
        return Err("Ange en projektmapp (root).".to_string());
    }
    let root_path = PathBuf::from(trimmed);
    if !root_path.is_dir() {
        return Err(format!("Projektmappen finns inte: {trimmed}"));
    }
    let canonical_root = canonical_clean_path(&root_path);
    let arch_path = canonical_root.join("docs").join("arch.json");
    if !arch_path.is_file() {
        return Err(format!(
            "Hittade ingen docs/arch.json i {}.",
            canonical_root.display()
        ));
    }
    let spec = load_arch_spec_in_root(&canonical_root, &arch_path)
        .map_err(|e| format!("Ogiltig docs/arch.json: {e}"))?;
    Ok((canonical_root, arch_path, spec.meta.project))
}

pub(super) fn handle_project_switch_post(req: Request, state: &RwLock<UiServerConfig>) {
    if !is_allowed_origin(&req) {
        respond_error(req, 403, "Otillåten Origin-header för projektbyte.");
        return;
    }
    let Some((req, bytes)) = read_json_body(req) else {
        return;
    };
    let body: ProjectSwitchBody = match serde_json::from_slice(&bytes) {
        Ok(b) => b,
        Err(e) => {
            respond_error(req, 400, &format!("Ogiltig projektbytes-JSON: {e}"));
            return;
        }
    };

    let (canonical_root, arch_path, project_name) = match validate_switch_target(&body.root) {
        Ok(ok) => ok,
        Err(msg) => {
            respond_error(req, 400, &msg);
            return;
        }
    };

    let (prefs_path, read_only) = {
        let Ok(mut cfg) = state.write() else {
            respond_error(req, 500, "Kunde inte uppdatera serverns projekttillstånd.");
            return;
        };
        let keep_writable = cfg.arch_write_enabled;
        let layout_file = canonical_root.join("docs").join("arch.layout.json");
        cfg.project_root = canonical_root.clone();
        cfg.arch_path = arch_path;
        cfg.layout_read_path = Some(layout_file.clone());
        cfg.default_base_ref = None;
        if keep_writable {
            cfg.layout_write_path = Some(layout_file);
            cfg.cache_path = Some(canonical_root.join(".nordarch").join("observed.json"));
            cfg.proposals_dir = Some(canonical_root.join(".nordarch").join("proposals"));
        } else {
            cfg.layout_write_path = None;
            cfg.cache_path = None;
            cfg.proposals_dir = None;
        }
        (cfg.user_prefs_path.clone(), !cfg.arch_write_enabled)
    };

    if let Some(pp) = prefs_path.as_deref() {
        if let Err(err) = record_recent_project(pp, &project_name, &canonical_root) {
            eprintln!("Varning: kunde inte spara senaste projekt i {}: {err}", pp.display());
        }
    }

    let resp = serde_json::json!({
        "switched": true,
        "project": project_name,
        "root": canonical_root.to_string_lossy(),
        "read_only": read_only,
    })
    .to_string();
    respond_json(req, 200, &resp);
}
