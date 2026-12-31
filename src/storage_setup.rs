use super::storage_docs::write_arch_atomic;
use super::storage_scan::join_rel_os_path;
use super::storage_write::{write_bytes_atomic, StorageError};
use crate::analyzer::{SetupExistingState, SetupPlan, SetupStepStatus};
use crate::schema::{
    is_safe_rel_path, is_valid_browser_choice, is_valid_theme_name, normalize_rel_path,
    strip_utf8_bom,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MAX_RECENT_PROJECTS: usize = 20;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentProject {
    pub name: String,
    pub root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserPrefsSpec {
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_projects: Vec<RecentProject>,
}

impl Default for UserPrefsSpec {
    fn default() -> Self {
        Self {
            schema_version: 1,
            theme: Some("dark".to_string()),
            lang: None,
            browser: None,
            recent_projects: Vec::new(),
        }
    }
}

pub fn inspect_setup_state(
    project_root: &Path,
    arch_path: &Path,
) -> Result<SetupExistingState, StorageError> {
    let arch_exists = arch_path.exists();
    let agents_path = project_root.join("AGENTS.md");
    let agents_md = if agents_path.exists() {
        let raw = std::fs::read_to_string(&agents_path).map_err(|e| {
            StorageError::new(format!(
                "Kunde inte läsa AGENTS.md ({}): {e}",
                agents_path.display()
            ))
        })?;
        Some(raw)
    } else {
        None
    };
    let hook_exists = project_root
        .join(".agents")
        .join("hooks")
        .join("nordarch-check.ps1")
        .exists();
    let hooks_json_exists = project_root.join(".agents").join("hooks.json").exists();
    let pre_commit_exists = project_root.join(".githooks").join("pre-commit").exists();

    Ok(SetupExistingState {
        arch_exists,
        agents_md,
        hook_exists,
        hooks_json_exists,
        pre_commit_exists,
    })
}

pub fn apply_setup_plan(
    project_root: &Path,
    arch_path: &Path,
    plan: &SetupPlan,
) -> Result<Vec<String>, StorageError> {
    let mut written = Vec::new();
    for action in &plan.actions {
        if action.status == SetupStepStatus::Keep {
            continue;
        }
        let norm_rel = normalize_rel_path(&action.path);
        if norm_rel == "docs/arch.json" {
            write_arch_atomic(arch_path, &plan.arch_spec)?;
            written.push(action.path.clone());
            continue;
        }
        if !is_safe_rel_path(&action.path) {
            return Err(StorageError::new(format!(
                "Osäker relativ sökväg i setup-plan: '{}'",
                action.path
            )));
        }
        if let Some(content) = &action.content {
            let target = join_rel_os_path(project_root, &norm_rel);
            write_bytes_atomic(&target, content.as_bytes())?;
            written.push(action.path.clone());
        }
    }
    Ok(written)
}

pub fn default_user_prefs_path() -> Option<PathBuf> {
    if let Some(raw) = std::env::var_os("NORDARCH_PREFS_PATH") {
        let trimmed = raw.to_string_lossy().trim().to_string();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    Some(dir.join("nordarch.prefs.json"))
}

pub fn load_user_prefs(path: &Path) -> Result<UserPrefsSpec, StorageError> {
    if !path.exists() {
        return Ok(UserPrefsSpec::default());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte läsa användarinställningar ({}): {e}",
            path.display()
        ))
    })?;
    let clean = strip_utf8_bom(&raw);
    let prefs: UserPrefsSpec = serde_json::from_str(clean).map_err(|e| {
        StorageError::new(format!(
            "Ogiltig inställnings-JSON ({}): {e}",
            path.display()
        ))
    })?;
    if prefs.schema_version != 1 {
        return Err(StorageError::new(format!(
            "Stödjer bara schema_version == 1 i användarinställningar (fick {}).",
            prefs.schema_version
        )));
    }
    Ok(prefs)
}

pub fn save_user_prefs_atomic(path: &Path, prefs: &UserPrefsSpec) -> Result<(), StorageError> {
    if prefs.schema_version != 1 {
        return Err(StorageError::new(format!(
            "schema_version måste vara 1 (fick {}).",
            prefs.schema_version
        )));
    }
    if let Some(theme) = &prefs.theme {
        if !is_valid_theme_name(theme) {
            return Err(StorageError::new(format!("Ogiltigt tema: '{theme}'.")));
        }
    }
    if let Some(lang) = &prefs.lang {
        if lang != "sv" && lang != "en" {
            return Err(StorageError::new(format!(
                "Ogiltigt språk: '{lang}' (använd 'sv' eller 'en')."
            )));
        }
    }
    if let Some(browser) = &prefs.browser {
        if !is_valid_browser_choice(browser) {
            return Err(StorageError::new(format!(
                "Ogiltigt webbläsarval: '{browser}' (använd 'auto', 'edge', 'chrome' eller 'system')."
            )));
        }
    }

    let mut clean_recent = Vec::with_capacity(prefs.recent_projects.len().min(MAX_RECENT_PROJECTS));
    let mut seen_keys = BTreeSet::new();
    for entry in &prefs.recent_projects {
        let root_trimmed = entry.root.trim();
        if root_trimmed.is_empty() {
            continue;
        }
        let key = normalize_root_key(root_trimmed);
        if !seen_keys.insert(key) {
            continue;
        }
        let name = entry.name.trim();
        let display_name = if name.is_empty() {
            Path::new(root_trimmed)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Project")
                .to_string()
        } else {
            name.to_string()
        };
        clean_recent.push(RecentProject {
            name: display_name,
            root: root_trimmed.to_string(),
        });
        if clean_recent.len() >= MAX_RECENT_PROJECTS {
            break;
        }
    }

    let sanitized = UserPrefsSpec {
        schema_version: 1,
        theme: prefs.theme.clone(),
        lang: prefs.lang.clone(),
        browser: prefs.browser.clone(),
        recent_projects: clean_recent,
    };
    let mut json = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| StorageError::new(format!("Kunde inte serialisera inställningar: {e}")))?;
    json.push('\n');
    write_bytes_atomic(path, json.as_bytes())
}

pub fn record_recent_project(
    path: &Path,
    name: &str,
    root: &Path,
) -> Result<UserPrefsSpec, StorageError> {
    let mut prefs = load_user_prefs(path)?;
    if !root.join("docs").join("arch.json").is_file() {
        return Ok(prefs);
    }

    let canonical = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let clean_root = strip_verbatim_prefix(&canonical);
    let target_key = normalize_root_key(&clean_root);

    let display_name = if !name.trim().is_empty() {
        name.trim().to_string()
    } else {
        canonical
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Project")
            .to_string()
    };

    prefs
        .recent_projects
        .retain(|p| normalize_root_key(&p.root) != target_key);
    prefs.recent_projects.insert(
        0,
        RecentProject {
            name: display_name,
            root: clean_root,
        },
    );
    if prefs.recent_projects.len() > MAX_RECENT_PROJECTS {
        prefs.recent_projects.truncate(MAX_RECENT_PROJECTS);
    }

    save_user_prefs_atomic(path, &prefs)?;
    Ok(prefs)
}

pub fn canonical_clean_path(path: &Path) -> PathBuf {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(strip_verbatim_prefix(&canon))
}

fn strip_verbatim_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

pub fn normalize_root_key(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .strip_prefix(r"\\?\")
        .unwrap_or(raw.trim())
        .trim_end_matches(['\\', '/']);
    let unified = trimmed.replace('\\', "/");
    if cfg!(windows) {
        unified.to_ascii_lowercase()
    } else {
        unified
    }
}
