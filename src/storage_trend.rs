use super::StorageError;
use crate::analyzer::{evaluate_architecture_with_docs, trend_point_from_analysis, TrendPoint};
use crate::schema::{ArchSpec, ObservedSnapshot};
use std::path::Path;
use std::process::Command;

const DEFAULT_TREND_LIMIT: usize = 6;
const MAX_TREND_LIMIT: usize = 20;

fn normalize_trend_limit(limit: usize) -> usize {
    if limit == 0 {
        DEFAULT_TREND_LIMIT
    } else {
        limit.clamp(1, MAX_TREND_LIMIT)
    }
}

struct GitLogEntry {
    commit: String,
    date: String,
    subject: String,
}

fn read_git_log_entries(
    project_root: &Path,
    limit: usize,
) -> Result<Vec<GitLogEntry>, StorageError> {
    let limit_arg = limit.to_string();
    let out = Command::new("git")
        .args(["-c", "core.quotepath=false"])
        .arg("-C")
        .arg(project_root)
        .args(["log", "-n", &limit_arg, "--format=%H%x09%cs%x09%s"])
        .output()
        .map_err(|e| StorageError::new(format!("Kunde inte köra git log: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(StorageError::new(if stderr.is_empty() {
            "git log misslyckades (saknar Git-historik eller commits).".to_string()
        } else {
            stderr
        }));
    }

    let raw = String::from_utf8_lossy(&out.stdout);
    let mut entries = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(3, '\t');
        let Some(commit) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let date = parts.next().map(str::trim).unwrap_or("").to_string();
        let subject = parts.next().map(str::trim).unwrap_or("").to_string();
        entries.push(GitLogEntry {
            commit: commit.to_string(),
            date,
            subject,
        });
    }
    Ok(entries)
}

fn evaluate_trend_point(
    entry: &GitLogEntry,
    spec: &ArchSpec,
    snap: &ObservedSnapshot,
) -> Result<TrendPoint, StorageError> {
    let analysis = evaluate_architecture_with_docs(spec, &snap.files, &snap.docs, false)
        .map_err(|err| StorageError::new(err.message))?;
    Ok(trend_point_from_analysis(
        &entry.commit,
        &entry.date,
        &entry.subject,
        &analysis,
    ))
}

pub fn collect_git_trend_points(
    project_root: &Path,
    arch_path: &Path,
    limit: usize,
) -> Result<Vec<TrendPoint>, StorageError> {
    collect_git_trend_points_with_fallback_spec(project_root, arch_path, None, limit)
}

pub fn collect_git_trend_points_with_fallback_spec(
    project_root: &Path,
    arch_path: &Path,
    fallback_spec: Option<&ArchSpec>,
    limit: usize,
) -> Result<Vec<TrendPoint>, StorageError> {
    let capped = normalize_trend_limit(limit);
    let mut entries = read_git_log_entries(project_root, capped)?;
    if entries.is_empty() {
        return Err(StorageError::new(
            "Hittade inga Git-commits i målmappen för hälsotrend.",
        ));
    }

    // git log ger nyast -> äldst; vänd till äldst -> nyast för tidslinje vänster -> höger.
    entries.reverse();

    let mut points = Vec::with_capacity(entries.len());
    let mut last_err: Option<String> = None;

    for entry in &entries {
        let (_resolved, spec, snap) =
            match super::storage_git_cache::load_git_baseline_read_only_cached(
                project_root,
                arch_path,
                &entry.commit,
            ) {
                Ok(baseline) => baseline,
                Err(err) => {
                    last_err = Some(err.message);
                    continue;
                }
            };
        match evaluate_trend_point(entry, &spec, &snap) {
            Ok(pt) => points.push(pt),
            Err(err) => last_err = Some(err.message),
        }
    }

    // Dag 1-stöd: om ingen av de senaste commitsen hade docs/arch.json i Git,
    // använd in-memory förhandsvisningskarta eller lokal/extern kartfil på disk.
    let spec_opt = if points.is_empty() {
        if let Some(spec) = fallback_spec {
            Some(spec.clone())
        } else if arch_path.is_file() {
            match super::storage_includes::load_arch_spec_in_root(project_root, arch_path) {
                Ok(s) => Some(s),
                Err(err) => {
                    last_err = Some(err.message);
                    None
                }
            }
        } else {
            None
        }
    } else {
        None
    };
    if let Some(active_spec) = spec_opt {
        let mut repo_prefix: Option<String> = None;
        for entry in &entries {
            let valid_ref = match super::validate_git_ref(&entry.commit) {
                Ok(r) => r,
                Err(err) => {
                    last_err = Some(err.message);
                    continue;
                }
            };
            if repo_prefix.is_none() {
                match super::storage_git::resolve_repo_prefix_and_verify(
                    project_root,
                    &valid_ref,
                ) {
                    Ok((_root, prefix)) => repo_prefix = Some(prefix),
                    Err(err) => {
                        last_err = Some(err.message);
                        continue;
                    }
                }
            }
            let prefix = repo_prefix.as_deref().unwrap_or("");
            let snap = match super::storage_git::scan_git_tree_for_spec(
                project_root,
                &valid_ref,
                prefix,
                &active_spec,
            ) {
                Ok(s) => s,
                Err(err) => {
                    last_err = Some(err.message);
                    continue;
                }
            };
            match evaluate_trend_point(entry, &active_spec, &snap) {
                Ok(pt) => points.push(pt),
                Err(err) => last_err = Some(err.message),
            }
        }
    }

    if points.is_empty() {
        let detail = last_err
            .map(|m| format!(" ({m})"))
            .unwrap_or_default();
        return Err(StorageError::new(format!(
            "Ingen av de senaste {capped} Git-commitsen innehöll en giltig docs/arch.json{detail}."
        )));
    }

    Ok(points)
}
