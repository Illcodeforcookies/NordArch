use super::local_server_http::{
    is_allowed_origin, read_json_body, respond_error, respond_json, UiServerConfig,
};
use crate::schema::is_valid_theme_name;
use crate::storage::{
    canonical_clean_path, load_arch_spec_in_root, load_user_prefs, normalize_root_key,
    record_recent_project, save_user_prefs_atomic, RecentProject, UserPrefsSpec,
};
use serde::Deserialize;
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
                let name = load_arch_spec_in_root(&canon_dir, &arch)
                    .map(|s| s.meta.project)
                    .unwrap_or_else(|_| {
                        canon_dir
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Project")
                            .to_string()
                    });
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
