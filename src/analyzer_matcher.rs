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
