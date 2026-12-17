use crate::scanner_cs::scan_csharp_source;
use crate::scanner_py::scan_python_source;
use crate::scanner_rs::scan_rust_source;
use crate::scanner_ts::scan_ts_source;
use crate::schema::ObservedFile;
use walkdir::DirEntry;

pub(super) const IGNORED_DIRS: &[&str] = &[
    ".git", "target", "node_modules", ".venv", "venv", "__pycache__",
    ".nordarch", "dist", "build", "bin", "obj", ".pytest_cache",
];

pub(super) fn scan_bytes_to_observed(
    rel_path: &str,
    bytes: &[u8],
    block_id: Option<String>,
    lang: Option<&str>,
    size_bytes: u64,
    mtime_ns: u128,
) -> ObservedFile {
    let lines = count_bytes_lines(bytes);

    let Some(lang_str) = lang else {
        return ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: None,
            size_bytes,
            mtime_ns,
            ..ObservedFile::default()
        };
    };

    let Ok(source) = std::str::from_utf8(bytes) else {
        return ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: Some(lang_str.to_string()),
            size_bytes,
            mtime_ns,
            parse_error: Some("Ogiltig UTF-8 i källfil".to_string()),
            ..ObservedFile::default()
        };
    };

    let scanned = match lang_str {
        "python" => scan_python_source(rel_path, source),
        "rust" => scan_rust_source(rel_path, source),
        "csharp" => scan_csharp_source(rel_path, source),
        "typescript" | "javascript" => scan_ts_source(rel_path, source),
        _ => unreachable!(),
    };

    match scanned {
        Ok(res) => ObservedFile {
            path: res.path,
            lines,
            block_id,
            language: Some(res.language),
            size_bytes,
            mtime_ns,
            imports: res.imports,
            reexports: res.reexports,
            modules: res.modules,
            symbols: res.symbols,
            ignored_test_items: res.ignored_test_items,
            parse_error: None,
        },
        Err(err) => ObservedFile {
            path: rel_path.to_string(),
            lines,
            block_id,
            language: Some(lang_str.to_string()),
            size_bytes,
            mtime_ns,
            parse_error: Some(err.message),
            ..ObservedFile::default()
        },
    }
}

pub(super) struct EnabledLangs {
    py: bool,
    rs: bool,
    cs: bool,
    ts: bool,
    js: bool,
}

impl EnabledLangs {
    pub(super) fn from_spec(langs: &[String]) -> Self {
        if langs.is_empty() {
            return Self { py: true, rs: true, cs: true, ts: true, js: true };
        }
        let has = |keys: &[&str]| {
            langs.iter().any(|l| keys.iter().any(|k| l.eq_ignore_ascii_case(k)))
        };
        Self {
            py: has(&["python", "py"]),
            rs: has(&["rust", "rs"]),
            cs: has(&["csharp", "c#", "cs"]),
            ts: has(&["typescript", "ts"]),
            js: has(&["javascript", "js"]),
        }
    }
}

pub(super) fn detect_enabled_language(rel_path: &str, flags: &EnabledLangs) -> Option<&'static str> {
    let lower = rel_path.to_ascii_lowercase();
    if flags.py && lower.ends_with(".py") {
        Some("python")
    } else if flags.rs && lower.ends_with(".rs") {
        Some("rust")
    } else if flags.cs && lower.ends_with(".cs") {
        Some("csharp")
    } else if flags.ts && has_any_suffix(&lower, &[".ts", ".tsx", ".mts", ".cts"]) {
        Some("typescript")
    } else if flags.js && has_any_suffix(&lower, &[".js", ".jsx", ".mjs", ".cjs"]) {
        Some("javascript")
    } else {
        None
    }
}

fn has_any_suffix(s: &str, exts: &[&str]) -> bool {
    exts.iter().any(|e| s.ends_with(e))
}

pub(super) fn detect_language_by_ext(norm_rel: &str) -> Option<&'static str> {
    detect_enabled_language(norm_rel, &EnabledLangs::from_spec(&[]))
}

pub(super) fn is_pure_test_path(norm_rel: &str) -> bool {
    let lower = norm_rel.to_ascii_lowercase();
    if lower.starts_with("tests/")
        || lower.contains("/tests/")
        || lower.starts_with("__tests__/")
        || lower.contains("/__tests__/")
    {
        return true;
    }
    let parts: Vec<&str> = lower.split('/').collect();
    if parts.len() > 1
        && parts[..parts.len() - 1]
            .iter()
            .any(|seg| seg.ends_with(".tests") || seg.ends_with(".test"))
    {
        return true;
    }
    if let Some(fname) = parts.last() {
        for ext in [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"] {
            if let Some(stem) = fname.strip_suffix(ext) {
                if stem.ends_with(".test") || stem.ends_with(".spec") {
                    return true;
                }
            }
        }
    }
    false
}

pub(super) fn is_ignored_dir(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    IGNORED_DIRS.contains(&name)
}

pub(super) fn count_bytes_lines(bytes: &[u8]) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.lines().count(),
        Err(_) => bytes.iter().filter(|&&b| b == b'\n').count(),
    }
}
