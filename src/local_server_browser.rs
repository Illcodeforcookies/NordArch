use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub(super) struct BrowserOption {
    pub id: &'static str,
    pub available: bool,
}

pub(super) fn detect_browsers() -> Vec<BrowserOption> {
    vec![
        BrowserOption {
            id: "system",
            available: true,
        },
        BrowserOption {
            id: "edge",
            available: find_browser_binary("edge").is_some(),
        },
        BrowserOption {
            id: "chrome",
            available: find_browser_binary("chrome").is_some(),
        },
    ]
}

pub(super) fn launch_browser(url: &str, preferred: Option<&str>) -> Result<(), String> {
    let order: &[&str] = match preferred.unwrap_or("system") {
        "edge" => &["edge", "chrome", "system"],
        "chrome" => &["chrome", "edge", "system"],
        "auto" => &["edge", "chrome", "system"],
        _ => &["system", "edge", "chrome"],
    };

    for choice in order {
        let ok = match *choice {
            "edge" => launch_chromium_app("edge", url),
            "chrome" => launch_chromium_app("chrome", url),
            _ => launch_system_default(url),
        };
        if ok {
            return Ok(());
        }
    }
    Err(format!("Kunde inte öppna webbläsare för {url}"))
}

fn find_browser_binary(kind: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let mut candidates: Vec<PathBuf> = Vec::new();
        let pf86 = PathBuf::from(r"C:\Program Files (x86)");
        let pf = PathBuf::from(r"C:\Program Files");
        let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);

        if kind == "edge" {
            candidates.push(pf86.join(r"Microsoft\Edge\Application\msedge.exe"));
            candidates.push(pf.join(r"Microsoft\Edge\Application\msedge.exe"));
            if let Some(la) = local_app {
                candidates.push(la.join(r"Microsoft\Edge\Application\msedge.exe"));
            }
        } else if kind == "chrome" {
            candidates.push(pf.join(r"Google\Chrome\Application\chrome.exe"));
            candidates.push(pf86.join(r"Google\Chrome\Application\chrome.exe"));
            if let Some(la) = local_app {
                candidates.push(la.join(r"Google\Chrome\Application\chrome.exe"));
            }
        }
        candidates.into_iter().find(|p| p.is_file())
    }
    #[cfg(target_os = "macos")]
    {
        use std::path::Path;
        let path = if kind == "edge" {
            Path::new("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge")
        } else {
            Path::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
        };
        return path.is_file().then(|| path.to_path_buf());
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let bins: &[&str] = if kind == "edge" {
            &["microsoft-edge", "microsoft-edge-stable"]
        } else {
            &["google-chrome", "chromium", "chromium-browser"]
        };
        for bin in bins {
            if Command::new("which")
                .arg(bin)
                .output()
                .is_ok_and(|o| o.status.success())
            {
                return Some(PathBuf::from(bin));
            }
        }
        None
    }
}

fn launch_chromium_app(kind: &str, url: &str) -> bool {
    let fallback = match (cfg!(windows), kind) {
        (true, "edge") => "msedge.exe",
        (true, _) => "chrome.exe",
        (false, "edge") => "microsoft-edge",
        (false, _) => "google-chrome",
    };
    let bin = find_browser_binary(kind).unwrap_or_else(|| PathBuf::from(fallback));
    if bin.to_string_lossy().contains(['\\', '/']) && !bin.is_file() {
        return false;
    }
    let app_arg = format!("--app={url}");
    Command::new(bin)
        .args([&app_arg, "--window-size=1440,860"])
        .spawn()
        .is_ok()
}

fn launch_system_default(url: &str) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        return Command::new("open").arg(url).spawn().is_ok();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        return Command::new("xdg-open").arg(url).spawn().is_ok();
    }
}
