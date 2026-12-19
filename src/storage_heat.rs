use super::storage_git::{resolve_repo_prefix, run_git_bytes, strip_prefix_ci, verify_commit_exists};
use super::{is_pure_test_path, StorageError, IGNORED_DIRS};
use crate::analyzer::{GitCommitTouch, GitFileTouch, MAX_HEAT_COMMITS};
use crate::schema::normalize_rel_path;
use std::path::Path;

pub const MAX_HEAT_DAYS: u32 = 3650;
const COMMIT_MARKER: &str = "__NORDARCH_COMMIT__\t";

pub fn collect_git_heat_commits(
    project_root: &Path,
    window_days: u32,
) -> Result<(Vec<GitCommitTouch>, bool), StorageError> {
    if window_days == 0 || window_days > MAX_HEAT_DAYS {
        return Err(StorageError::new(format!(
            "Ogiltigt dagfönster för värmeanalys: {window_days} (kräver 1–{MAX_HEAT_DAYS})."
        )));
    }
    let (_canon_root, repo_prefix) = resolve_repo_prefix(project_root)?;
    if !verify_commit_exists(project_root, "HEAD") {
        return Ok((Vec::new(), false));
    }
    let limit_arg = (MAX_HEAT_COMMITS + 1).to_string();
    let since_arg = format!("--since={window_days}.days.ago");
    let raw = run_git_bytes(
        project_root,
        &[
            "log",
            "--no-merges",
            "--no-renames",
            "--numstat",
            "-n",
            &limit_arg,
            &since_arg,
            "--format=__NORDARCH_COMMIT__%x09%H%x09%cs",
        ],
    )?;
    let text = String::from_utf8_lossy(&raw);
    let mut commits = parse_git_numstat_log(&text, &repo_prefix);
    let limit_reached = commits.len() > MAX_HEAT_COMMITS;
    if limit_reached {
        commits.truncate(MAX_HEAT_COMMITS);
    }
    Ok((commits, limit_reached))
}

fn parse_git_numstat_log(text: &str, repo_prefix: &str) -> Vec<GitCommitTouch> {
    let mut commits: Vec<GitCommitTouch> = Vec::new();
    let mut current: Option<GitCommitTouch> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix(COMMIT_MARKER) {
            if let Some(prev) = current.take() {
                commits.push(prev);
            }
            let mut parts = rest.splitn(2, '\t');
            let hash = parts.next().map(str::trim).unwrap_or("").to_string();
            let date = parts.next().map(str::trim).unwrap_or("").to_string();
            if !hash.is_empty() {
                current = Some(GitCommitTouch {
                    hash,
                    date,
                    files: Vec::new(),
                });
            }
            continue;
        }

        let Some(active) = current.as_mut() else {
            continue;
        };
        let mut cols = line.splitn(3, '\t');
        let (Some(add_s), Some(del_s), Some(path_raw)) = (cols.next(), cols.next(), cols.next())
        else {
            continue;
        };
        let added = add_s.trim().parse::<usize>().unwrap_or(0);
        let deleted = del_s.trim().parse::<usize>().unwrap_or(0);
        let git_path = normalize_rel_path(path_raw.trim());
        let rel = if repo_prefix.is_empty() {
            git_path
        } else if let Some(stripped) = strip_prefix_ci(&git_path, repo_prefix) {
            normalize_rel_path(&stripped)
        } else {
            continue;
        };
        if rel.is_empty()
            || rel == "."
            || rel.split('/').any(|s| IGNORED_DIRS.contains(&s))
            || is_pure_test_path(&rel)
        {
            continue;
        }
        active.files.push(GitFileTouch {
            path: rel,
            added,
            deleted,
        });
    }

    if let Some(last) = current.take() {
        commits.push(last);
    }
    commits
}
