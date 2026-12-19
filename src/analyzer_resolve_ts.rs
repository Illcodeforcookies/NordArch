use crate::schema::{normalize_rel_path, ArchSpec, ObservedFile};
use std::collections::BTreeSet;

const TS_EXTS: &[&str] = &[
    ".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs", ".d.ts",
];

const INDEX_CANDIDATES: &[&str] = &[
    "index.ts",
    "index.tsx",
    "index.mts",
    "index.cts",
    "index.js",
    "index.jsx",
    "index.mjs",
    "index.cjs",
    "index.d.ts",
];

pub(super) struct TsIndex {
    ts_files: BTreeSet<String>,
    alias_roots: Vec<String>,
}

impl TsIndex {
    pub(super) fn build(spec: &ArchSpec, files: &[ObservedFile]) -> Self {
        let mut ts_files = BTreeSet::new();
        let mut has_src = false;
        for f in files {
            if is_ts_or_js_file(f) {
                if f.path.starts_with("src/") {
                    has_src = true;
                }
                ts_files.insert(f.path.clone());
            }
        }

        let mut root_set: BTreeSet<String> = BTreeSet::new();
        for root in &spec.meta.roots {
            let norm = normalize_rel_path(root);
            root_set.insert(norm);
        }
        if has_src {
            root_set.insert("src".to_string());
        }
        root_set.insert(".".to_string());

        let mut alias_roots: Vec<String> = root_set.into_iter().collect();
        alias_roots.sort_by(|a, b| {
            let a_is_dot = a == ".";
            let b_is_dot = b == ".";
            a_is_dot
                .cmp(&b_is_dot)
                .then_with(|| b.len().cmp(&a.len()))
                .then_with(|| a.cmp(b))
        });

        Self {
            ts_files,
            alias_roots,
        }
    }

    pub(super) fn resolve_specifier(
        &self,
        from_file: &str,
        raw: &str,
    ) -> Option<(String, Option<String>)> {
        let (raw_spec, sym_opt) = match raw.split_once("::") {
            Some((m, s)) => (m, Some(s.to_string())),
            None => (raw, None),
        };
        let clean_spec = raw_spec.split(['?', '#']).next().unwrap_or(raw_spec).trim();
        if clean_spec.is_empty() {
            return None;
        }

        if clean_spec.starts_with("./")
            || clean_spec.starts_with("../")
            || clean_spec == "."
            || clean_spec == ".."
        {
            let parent = parent_dir(from_file).unwrap_or("");
            let joined = join_rel_ts_path(parent, clean_spec)?;
            return self.lookup_candidates(&joined).map(|p| (p, sym_opt));
        }

        if let Some(rest) = clean_spec
            .strip_prefix("@/")
            .or_else(|| clean_spec.strip_prefix("~/"))
        {
            let rest_clean = rest.trim_start_matches('/');
            for base in &self.alias_roots {
                let candidate = if base == "." {
                    rest_clean.to_string()
                } else if rest_clean.is_empty() {
                    base.clone()
                } else {
                    format!("{base}/{rest_clean}")
                };
                if let Some(found) = self.lookup_candidates(&candidate) {
                    return Some((found, sym_opt));
                }
            }
            return None;
        }

        if let Some(abs_rest) = clean_spec.strip_prefix('/') {
            let norm = normalize_rel_path(abs_rest);
            return self.lookup_candidates(&norm).map(|p| (p, sym_opt));
        }

        // Icke-relativa specifiers kan vara rotrelativa (t.ex. `src/foo`) om exakt träff finns;
        // annars är det externa npm-/node-paket som ignoreras.
        if !clean_spec.starts_with("node:") {
            for base in &self.alias_roots {
                let candidate = if base == "." {
                    clean_spec.to_string()
                } else {
                    format!("{base}/{clean_spec}")
                };
                if let Some(found) = self.lookup_candidates(&candidate) {
                    return Some((found, sym_opt));
                }
            }
        }
        None
    }

    fn lookup_candidates(&self, target: &str) -> Option<String> {
        let norm = normalize_rel_path(target);
        if self.ts_files.contains(&norm) {
            return Some(norm);
        }

        for (js_ext, ts_alts) in [
            (".js", &[".ts", ".tsx", ".d.ts", ".js"][..]),
            (".jsx", &[".tsx", ".jsx", ".ts"][..]),
            (".mjs", &[".mts", ".mjs"][..]),
            (".cjs", &[".cts", ".cjs"][..]),
        ] {
            if let Some(stem) = norm.strip_suffix(js_ext) {
                for alt in ts_alts {
                    let cand = format!("{stem}{alt}");
                    if self.ts_files.contains(&cand) {
                        return Some(cand);
                    }
                }
            }
        }

        for ext in TS_EXTS {
            let cand = format!("{norm}{ext}");
            if self.ts_files.contains(&cand) {
                return Some(cand);
            }
        }

        for idx in INDEX_CANDIDATES {
            let cand = if norm == "." {
                (*idx).to_string()
            } else {
                format!("{norm}/{idx}")
            };
            if self.ts_files.contains(&cand) {
                return Some(cand);
            }
        }

        None
    }
}

pub(super) fn is_ts_or_js_file(file: &ObservedFile) -> bool {
    if matches!(
        file.language.as_deref(),
        Some("typescript") | Some("javascript")
    ) {
        return true;
    }
    file.language.is_none() && has_ts_or_js_ext(&file.path)
}

pub(super) fn has_ts_or_js_ext(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    TS_EXTS.iter().any(|ext| lower.ends_with(ext))
}

fn parent_dir(path: &str) -> Option<&str> {
    let (dir, _) = path.rsplit_once('/')?;
    if dir.is_empty() {
        None
    } else {
        Some(dir)
    }
}

fn join_rel_ts_path(base_dir: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<String> = if base_dir.is_empty() || base_dir == "." {
        Vec::new()
    } else {
        base_dir
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .map(str::to_string)
            .collect()
    };
    for seg in rel.replace('\\', "/").split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other.to_string()),
        }
    }
    if parts.is_empty() {
        Some(".".to_string())
    } else {
        Some(parts.join("/"))
    }
}
