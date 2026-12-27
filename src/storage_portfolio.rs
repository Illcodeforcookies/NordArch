use super::storage_includes::load_arch_spec_in_root;
use super::storage_setup::{canonical_clean_path, normalize_root_key, RecentProject};
use crate::analyzer::build_portfolio_project_card;
use crate::schema::{
    strip_utf8_bom, ObservedSnapshot, PortfolioProjectCard, PortfolioReport,
    OBSERVED_SCANNER_VERSION,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

pub fn collect_portfolio_report(
    current_root: &Path,
    projects: &[RecentProject],
) -> PortfolioReport {
    let current_clean = canonical_clean_path(current_root)
        .to_string_lossy()
        .to_string();
    let current_key = normalize_root_key(&current_clean);

    let mut seen_keys = BTreeSet::new();
    let mut cards = Vec::with_capacity(projects.len());

    for entry in projects {
        let root_trimmed = entry.root.trim();
        if root_trimmed.is_empty() {
            continue;
        }
        let raw_path = Path::new(root_trimmed);
        let clean_root = if raw_path.exists() {
            canonical_clean_path(raw_path).to_string_lossy().to_string()
        } else {
            root_trimmed.to_string()
        };
        let key = normalize_root_key(&clean_root);
        if !seen_keys.insert(key.clone()) {
            continue;
        }
        let is_current = key == current_key;
        let fallback_name = fallback_project_name(&entry.name, raw_path);

        if !raw_path.is_dir() {
            cards.push(build_error_card(
                fallback_name,
                clean_root,
                is_current,
                0,
                None,
                "Projektmappen hittades inte.",
            ));
            continue;
        }

        let nordarch_dir = raw_path.join(".nordarch");
        let pending_proposals = count_pending_proposals(&nordarch_dir.join("proposals"));
        let active_mission = read_active_mission(&nordarch_dir.join("mission.json"));

        let arch_path = raw_path.join("docs").join("arch.json");
        if !arch_path.is_file() {
            cards.push(build_error_card(
                fallback_name,
                clean_root,
                is_current,
                pending_proposals,
                active_mission,
                "Saknar docs/arch.json.",
            ));
            continue;
        }

        let spec = match load_arch_spec_in_root(raw_path, &arch_path) {
            Ok(spec) => spec,
            Err(err) => {
                cards.push(build_error_card(
                    fallback_name,
                    clean_root,
                    is_current,
                    pending_proposals,
                    active_mission,
                    &err.message,
                ));
                continue;
            }
        };

        // Läs enbart befintlig cachefil — skanna aldrig källfiler vid portföljlistning.
        let snapshot =
            read_valid_observed_snapshot(&nordarch_dir.join("observed.json"), &spec.meta.project);
        let display_name = if !entry.name.trim().is_empty() {
            entry.name.trim()
        } else if !spec.meta.project.trim().is_empty() {
            spec.meta.project.trim()
        } else {
            &fallback_name
        };

        cards.push(build_portfolio_project_card(
            display_name,
            &clean_root,
            is_current,
            &spec,
            snapshot.as_ref(),
            pending_proposals,
            active_mission,
        ));
    }

    PortfolioReport {
        current_root: current_clean,
        projects: cards,
    }
}

fn read_valid_observed_snapshot(path: &Path, project: &str) -> Option<ObservedSnapshot> {
    if !path.is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(path).ok()?;
    let clean = strip_utf8_bom(&raw);
    let snap: ObservedSnapshot = serde_json::from_str(clean).ok()?;
    if snap.schema_version != 1
        || snap.scanner_version != OBSERVED_SCANNER_VERSION
        || snap.project != project
    {
        return None;
    }
    Some(snap)
}

fn count_pending_proposals(proposals_dir: &Path) -> usize {
    if !proposals_dir.is_dir() {
        return 0;
    }
    let Ok(rd) = std::fs::read_dir(proposals_dir) else {
        return 0;
    };
    rd.flatten()
        .filter(|entry| {
            let path = entry.path();
            path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .count()
}

fn read_active_mission(mission_path: &Path) -> Option<String> {
    if !mission_path.is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(mission_path).ok()?;
    let clean = strip_utf8_bom(&raw);
    let value: Value = serde_json::from_str(clean).ok()?;
    let obj = value.as_object()?;
    if let Some(sv) = obj.get("schema_version") {
        if sv.as_u64() != Some(1) {
            return None;
        }
    }
    obj.get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            obj.get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(str::to_string)
}

fn fallback_project_name(raw_name: &str, path: &Path) -> String {
    let trimmed = raw_name.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    path.file_name()
        .and_then(|n| n.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Project")
        .to_string()
}

fn build_error_card(
    name: String,
    root: String,
    is_current: bool,
    pending_proposals: usize,
    active_mission: Option<String>,
    error: &str,
) -> PortfolioProjectCard {
    PortfolioProjectCard {
        name,
        root,
        is_current,
        health: "unknown".to_string(),
        red_count: 0,
        yellow_count: 0,
        block_count: 0,
        file_count: 0,
        pending_proposals,
        cached: false,
        top_risk_block: None,
        active_mission,
        error: Some(error.to_string()),
    }
}
