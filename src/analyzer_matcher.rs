use super::analyzer_types::AnalyzerError;
use crate::schema::{normalize_rel_path, ArchSpec};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

struct CompiledRule {
    block_id: String,
    is_exact: bool,
    literal_len: usize,
    glob: globset::Glob,
}

pub struct BlockMatcher {
    rule_blocks: Vec<String>,
    glob_set: GlobSet,
}

impl BlockMatcher {
    pub fn new(spec: &ArchSpec) -> Result<Self, AnalyzerError> {
        let mut rules = Vec::new();
        for block in &spec.blocks {
            for pat in &block.paths {
                let norm = normalize_rel_path(pat);
                let is_exact = !norm.contains('*') && !norm.contains('?') && !norm.contains('[');
                let literal_len = norm
                    .chars()
                    .filter(|c| !matches!(c, '*' | '?' | '[' | ']'))
                    .count();
                let glob = GlobBuilder::new(&norm)
                    .literal_separator(true)
                    .build()
                    .map_err(|e| {
                        AnalyzerError::new(format!(
                            "Ogiltigt globmönster '{norm}' i kloss '{}': {e}",
                            block.id
                        ))
                    })?;
                rules.push(CompiledRule {
                    block_id: block.id.clone(),
                    is_exact,
                    literal_len,
                    glob,
                });
            }
        }
        // Deterministisk specificitetsordning: exakt sökväg > fler bokstavliga tecken > alfabetiskt block_id.
        rules.sort_by(|a, b| {
            b.is_exact
                .cmp(&a.is_exact)
                .then_with(|| b.literal_len.cmp(&a.literal_len))
                .then_with(|| a.block_id.cmp(&b.block_id))
        });
        let mut builder = GlobSetBuilder::new();
        let mut rule_blocks = Vec::with_capacity(rules.len());
        for rule in rules {
            builder.add(rule.glob);
            rule_blocks.push(rule.block_id);
        }
        let glob_set = builder
            .build()
            .map_err(|e| AnalyzerError::new(format!("Kunde inte kompilera GlobSet: {e}")))?;
        Ok(Self {
            rule_blocks,
            glob_set,
        })
    }

    pub fn match_path(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path);
        self.glob_set
            .matches(&norm)
            .into_iter()
            .min()
            .map(|idx| self.rule_blocks[idx].clone())
    }
}

#[derive(Clone)]
pub struct ExcludeMatcher {
    is_empty: bool,
    file_globs: GlobSet,
    dir_globs: GlobSet,
}

impl Default for ExcludeMatcher {
    fn default() -> Self {
        Self {
            is_empty: true,
            file_globs: GlobSet::empty(),
            dir_globs: GlobSet::empty(),
        }
    }
}

impl ExcludeMatcher {
    pub fn new(spec: &ArchSpec) -> Result<Self, AnalyzerError> {
        Self::from_patterns(&spec.meta.exclude_paths)
    }

    pub fn from_patterns(patterns: &[String]) -> Result<Self, AnalyzerError> {
        if patterns.is_empty() {
            return Ok(Self::default());
        }
        let mut file_builder = GlobSetBuilder::new();
        let mut dir_builder = GlobSetBuilder::new();
        for pat in patterns {
            let norm = normalize_rel_path(pat);
            if norm.is_empty() || norm == "." || norm == "**" {
                return Err(AnalyzerError::new(format!(
                    "Ogiltigt undantagsmönster '{pat}' i meta.exclude_paths."
                )));
            }
            add_exclude_pattern(&mut file_builder, &mut dir_builder, &norm, pat)?;
        }
        let file_globs = file_builder
            .build()
            .map_err(|e| AnalyzerError::new(format!("Kunde inte kompilera exclude_paths: {e}")))?;
        let dir_globs = dir_builder.build().map_err(|e| {
            AnalyzerError::new(format!("Kunde inte kompilera exclude_paths för mappar: {e}"))
        })?;
        Ok(Self {
            is_empty: false,
            file_globs,
            dir_globs,
        })
    }

    pub(crate) fn from_valid_patterns(patterns: &[String]) -> Self {
        if patterns.is_empty() {
            return Self::default();
        }
        let mut file_builder = GlobSetBuilder::new();
        let mut dir_builder = GlobSetBuilder::new();
        let mut added = false;
        for pat in patterns {
            let norm = normalize_rel_path(pat);
            if norm.is_empty() || norm == "." || norm == "**" {
                continue;
            }
            if add_exclude_pattern(&mut file_builder, &mut dir_builder, &norm, pat).is_ok() {
                added = true;
            }
        }
        if !added {
            return Self::default();
        }
        let (Ok(file_globs), Ok(dir_globs)) = (file_builder.build(), dir_builder.build()) else {
            return Self::default();
        };
        Self {
            is_empty: false,
            file_globs,
            dir_globs,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.is_empty
    }

    pub fn is_excluded(&self, rel_path: &str) -> bool {
        if self.is_empty {
            return false;
        }
        self.file_globs.is_match(normalize_rel_path(rel_path))
    }

    pub fn is_excluded_dir(&self, rel_dir: &str) -> bool {
        if self.is_empty {
            return false;
        }
        let norm = normalize_rel_path(rel_dir);
        if norm == "." {
            return false;
        }
        self.dir_globs.is_match(norm)
    }
}

fn add_exclude_pattern(
    file_builder: &mut GlobSetBuilder,
    dir_builder: &mut GlobSetBuilder,
    norm: &str,
    raw_label: &str,
) -> Result<(), AnalyzerError> {
    let file_glob = build_exclude_glob(norm, raw_label)?;
    let has_glob =
        norm.contains('*') || norm.contains('?') || norm.contains('[') || norm.contains('{');
    if !has_glob {
        let nested = format!("{norm}/**");
        let g_nested_file = build_exclude_glob(&nested, raw_label)?;
        let g_dir = build_exclude_glob(norm, raw_label)?;
        let g_nested_dir = build_exclude_glob(&nested, raw_label)?;
        file_builder.add(file_glob);
        file_builder.add(g_nested_file);
        dir_builder.add(g_dir);
        dir_builder.add(g_nested_dir);
        return Ok(());
    }
    if let Some(base) = norm
        .strip_suffix("/**/*")
        .or_else(|| norm.strip_suffix("/**"))
    {
        if !base.is_empty() && base != "." && base != "**" {
            let nested = format!("{base}/**");
            let g_base = build_exclude_glob(base, raw_label)?;
            let g_nested_dir = build_exclude_glob(&nested, raw_label)?;
            dir_builder.add(g_base);
            dir_builder.add(g_nested_dir);
        }
    }
    file_builder.add(file_glob);
    Ok(())
}

fn build_exclude_glob(pattern: &str, raw_label: &str) -> Result<globset::Glob, AnalyzerError> {
    GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
        .map_err(|e| {
            AnalyzerError::new(format!(
                "Ogiltigt globmönster '{raw_label}' i meta.exclude_paths: {e}"
            ))
        })
}
