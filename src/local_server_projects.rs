use super::local_server_browser::detect_browsers;
use super::local_server_http::{
    is_allowed_origin, query_param, read_json_body, resolve_runtime_spec, respond_error,
    respond_json, UiRuntimeState, UiServerConfig,
};
use crate::analyzer::generate_initial_arch;
use crate::schema::{is_valid_browser_choice, is_valid_theme_name, ArchSpec};
use crate::storage::{
    canonical_clean_path, discover_init_inputs, load_arch_spec_in_root, load_user_prefs,
    normalize_root_key, record_recent_project, save_user_prefs_atomic, RecentProject,
    UserPrefsSpec,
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
    browser: Option<String>,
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
    is_code_project: bool,
    project_name: Option<String>,
}

fn looks_like_code_dir(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in rd.flatten().take(120) {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let path = entry.path();
        if matches!(
            name.as_str(),
            "cargo.toml"
                | "pyproject.toml"
                | "setup.py"
                | "package.json"
                | "tsconfig.json"
                | "src"
                | "crates"
                | "packages"
        ) {
            return true;
        }
        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "sln" | "csproj" | "py" | "rs" | "ts" | "tsx" | "js" | "jsx" | "sql"
                ) {
                    return true;
                }
            }
        }
    }
    false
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

    let current_is_code_project = !current_has_arch && looks_like_code_dir(&canon_dir);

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
        let is_code_project = !has_arch && looks_like_code_dir(&dir);
        let canon_entry = canonical_clean_path(&dir);
        let canon_arch = canon_entry.join("docs").join("arch.json");
        let project_name = if has_arch {
            Some(resolve_dir_project_name(&canon_entry, &canon_arch))
        } else {
            None
        };
        entries.push(BrowseDirEntry {
            name,
            path: canon_entry.to_string_lossy().to_string(),
            has_arch,
            is_code_project,
            project_name,
        });
    }
    entries.sort_by(|a, b| {
        b.has_arch
            .cmp(&a.has_arch)
            .then_with(|| b.is_code_project.cmp(&a.is_code_project))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    let truncated = entries.len() > MAX_BROWSE_ENTRIES;
    entries.truncate(MAX_BROWSE_ENTRIES);

    let body = serde_json::json!({
        "current_path": canon_dir.to_string_lossy(),
        "parent_path": parent_path,
        "current_has_arch": current_has_arch,
        "current_is_code_project": current_is_code_project,
        "current_project_name": current_project_name,
        "drives": list_drive_roots(),
        "truncated": truncated,
        "entries": entries,
    })
    .to_string();
    respond_json(req, 200, &body);
}

pub(super) fn collect_known_projects(state: &UiRuntimeState) -> (PathBuf, Vec<RecentProject>) {
    let config = &state.config;
    let canonical_current = canonical_clean_path(&config.project_root);
    let current_root = canonical_current.to_string_lossy().to_string();
    let current_project = resolve_runtime_spec(state)
        .map(|s| s.meta.project)
        .unwrap_or_else(|_| dir_fallback_name(&canonical_current));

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
        name: current_project,
        root: current_root,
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
        let temp_key = normalize_root_key(&canonical_clean_path(&std::env::temp_dir()).to_string_lossy());
        let parent_key = normalize_root_key(&parent.to_string_lossy());
        if parent_key != temp_key {
            if let Ok(entries) = std::fs::read_dir(parent) {
                let mut sibling_dirs: Vec<PathBuf> = entries
                    .flatten()
                    .take(200)
                    .filter(|e| !is_skipped_browse_dir(&e.file_name().to_string_lossy()))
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
    }

    (canonical_current, projects)
}

pub(super) fn handle_projects_get(req: Request, state: &UiRuntimeState) {
    let config = &state.config;
    let (canonical_current, projects) = collect_known_projects(state);
    let current_root = canonical_current.to_string_lossy().to_string();
    let current_project = projects
        .first()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| dir_fallback_name(&canonical_current));

    let prefs = config
        .user_prefs_path
        .as_deref()
        .and_then(|p| load_user_prefs(p).ok())
        .unwrap_or_default();

    let body = serde_json::json!({
        "current_root": current_root,
        "current_project": current_project,
        "read_only": !config.arch_write_enabled,
        "preview": state.preview_spec.is_some(),
        "can_activate": state.base_writable && state.preview_spec.is_some() && !state.open_picker_on_load,
        "desktop_app": state.desktop_app,
        "open_picker_on_load": state.open_picker_on_load,
        "needs_browser_choice": state.prompt_browser_setup && prefs.browser.is_none(),
        "available_browsers": detect_browsers(),
        "projects": projects,
        "prefs": {
            "theme": prefs.theme,
            "lang": prefs.lang,
            "browser": prefs.browser,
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
    if let Some(browser) = &patch.browser {
        if !is_valid_browser_choice(browser) {
            respond_error(req, 400, &format!("Ogiltigt webbläsarval: '{browser}'."));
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
    if let Some(browser) = patch.browser {
        prefs.browser = Some(browser);
    }

    match save_user_prefs_atomic(prefs_path, &prefs) {
        Ok(()) => {
            let body = serde_json::json!({
                "saved": true,
                "theme": prefs.theme,
                "lang": prefs.lang,
                "browser": prefs.browser,
            })
            .to_string();
            respond_json(req, 200, &body);
        }
        Err(e) => respond_error(req, 500, &e.to_string()),
    }
}

struct SwitchResolution {
    canonical_root: PathBuf,
    arch_path: PathBuf,
    project_name: String,
    preview_spec: Option<ArchSpec>,
}

fn resolve_switch_target(raw_root: &str) -> Result<SwitchResolution, String> {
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
    if arch_path.is_file() {
        let spec = load_arch_spec_in_root(&canonical_root, &arch_path)
            .map_err(|e| format!("Ogiltig docs/arch.json: {e}"))?;
        return Ok(SwitchResolution {
            canonical_root,
            arch_path,
            project_name: spec.meta.project,
            preview_spec: None,
        });
    }
    let discovery = discover_init_inputs(&canonical_root, None).map_err(|_| {
        format!(
            "Hittade varken docs/arch.json eller källkod (Python, Rust, C#, TypeScript/JS) i {}.",
            canonical_root.display()
        )
    })?;
    if discovery.languages.is_empty() {
        return Err(format!(
            "Hittade varken docs/arch.json eller källkod i {}.",
            canonical_root.display()
        ));
    }
    let preview = generate_initial_arch(&discovery, true);
    Ok(SwitchResolution {
        canonical_root,
        arch_path,
        project_name: preview.meta.project.clone(),
        preview_spec: Some(preview),
    })
}

pub(super) fn handle_project_switch_post(req: Request, state: &RwLock<UiRuntimeState>) {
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

    let resolved = match resolve_switch_target(&body.root) {
        Ok(ok) => ok,
        Err(msg) => {
            respond_error(req, 400, &msg);
            return;
        }
    };
    let is_preview = resolved.preview_spec.is_some();

    let (prefs_path, read_only) = {
        let Ok(mut guard) = state.write() else {
            respond_error(req, 500, "Kunde inte uppdatera serverns projekttillstånd.");
            return;
        };
        let can_write = guard.base_writable && !is_preview;
        let layout_file = resolved.canonical_root.join("docs").join("arch.layout.json");
        guard.preview_spec = resolved.preview_spec;
        guard.open_picker_on_load = false;
        guard.config.project_root = resolved.canonical_root.clone();
        guard.config.arch_path = resolved.arch_path;
        guard.config.layout_read_path = Some(layout_file.clone());
        guard.config.default_base_ref = None;
        guard.config.arch_write_enabled = can_write;
        if can_write {
            guard.config.layout_write_path = Some(layout_file);
            guard.config.cache_path =
                Some(resolved.canonical_root.join(".nordarch").join("observed.json"));
            guard.config.proposals_dir =
                Some(resolved.canonical_root.join(".nordarch").join("proposals"));
        } else {
            guard.config.layout_write_path = None;
            guard.config.cache_path = None;
            guard.config.proposals_dir = None;
        }
        (guard.config.user_prefs_path.clone(), !can_write)
    };

    if !is_preview {
        if let Some(pp) = prefs_path.as_deref() {
            if let Err(err) =
                record_recent_project(pp, &resolved.project_name, &resolved.canonical_root)
            {
                eprintln!(
                    "Varning: kunde inte spara senaste projekt i {}: {err}",
                    pp.display()
                );
            }
        }
    }

    let resp = serde_json::json!({
        "switched": true,
        "project": resolved.project_name,
        "root": resolved.canonical_root.to_string_lossy(),
        "read_only": read_only,
        "preview": is_preview,
    })
    .to_string();
    respond_json(req, 200, &resp);
}
