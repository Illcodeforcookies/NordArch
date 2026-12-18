use super::StorageError;
use crate::analyzer::{evaluate_architecture_with_docs, trend_point_from_analysis, TrendPoint};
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

pub fn collect_git_trend_points(
    project_root: &Path,
    arch_path: &Path,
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
            match super::load_git_baseline(project_root, arch_path, &entry.commit) {
                Ok(baseline) => baseline,
                Err(err) => {
                    last_err = Some(err.message);
                    continue;
                }
            };
        let analysis = match evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, false)
        {
            Ok(a) => a,
            Err(err) => {
                last_err = Some(err.message);
                continue;
            }
        };
        points.push(trend_point_from_analysis(
            &entry.commit,
            &entry.date,
            &entry.subject,
            &analysis,
        ));
    }

    // Dag 1-stöd: om ingen av de senaste commitsen hade docs/arch.json i Git,
    // men en giltig lokal/extern kartfil finns på disk, utvärdera historiken skrivskyddat mot den.
    if points.is_empty() && arch_path.is_file() {
        match super::storage_includes::load_arch_spec_in_root(project_root, arch_path) {
            Ok(fallback_spec) => {
                for entry in &entries {
                    let (_resolved, snap) = match super::storage_git::load_git_snapshot_for_spec(
                        project_root,
                        &fallback_spec,
                        &entry.commit,
                    ) {
                        Ok(res) => res,
                        Err(err) => {
                            last_err = Some(err.message);
                            continue;
                        }
                    };
                    let analysis = match evaluate_architecture_with_docs(
                        &fallback_spec,
                        &snap.files,
                        &snap.docs,
                        false,
                    ) {
                        Ok(a) => a,
                        Err(err) => {
                            last_err = Some(err.message);
                            continue;
                        }
                    };
                    points.push(trend_point_from_analysis(
                        &entry.commit,
                        &entry.date,
                        &entry.subject,
                        &analysis,
                    ));
                }
            }
            Err(err) => {
                last_err = Some(err.message);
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
