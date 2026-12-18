#![cfg_attr(windows, windows_subsystem = "windows")]

use nordarch::local_server::{serve_ui_desktop, UiServerConfig};
use nordarch::storage::default_user_prefs_path;
use std::path::PathBuf;

fn main() {
    let project_root = PathBuf::from(".");
    let arch_path = project_root.join("docs").join("arch.json");
    let default_layout = project_root.join("docs").join("arch.layout.json");
    let config = UiServerConfig {
        project_root: project_root.clone(),
        arch_path,
        cache_path: Some(project_root.join(".nordarch").join("observed.json")),
        layout_read_path: Some(default_layout.clone()),
        layout_write_path: Some(default_layout),
        proposals_dir: Some(project_root.join(".nordarch").join("proposals")),
        user_prefs_path: default_user_prefs_path(),
        arch_write_enabled: true,
        default_base_ref: None,
        port: 0,
    };
    if let Err(err) = serve_ui_desktop(config, true, true) {
        eprintln!("Kunde inte starta NordArch: {err}");
        std::process::exit(1);
    }
}
