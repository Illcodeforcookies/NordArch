#[path = "schema_canonical.rs"]
mod schema_canonical;
#[path = "schema_contracts.rs"]
mod schema_contracts;
#[path = "schema_dupes.rs"]
mod schema_dupes;
#[path = "schema_i18n.rs"]
mod schema_i18n;
#[path = "schema_observed.rs"]
mod schema_observed;
#[path = "schema_types.rs"]
mod schema_types;
#[path = "schema_v2.rs"]
mod schema_v2;
#[path = "schema_validate.rs"]
mod schema_validate;

pub use schema_canonical::{canonical_rules_hash, fnv1a_64_hex};
pub use schema_contracts::{
    extract_first_doc_line, extract_preceding_comment, normalize_ref_idents, normalize_signature,
    sort_contracts, CommentStyle, ContractItem, ContractKind, ContractMember, LineIndex,
};
pub use schema_dupes::{
    build_function_fingerprint, coarse_type_code, format_fn_shape,
    normalize_allow_duplicate_pair_key, split_identifier_words, splitmix64, FunctionFingerprint,
    NormToken, DUPE_SHINGLE_N, DUPE_SKETCH_K, MIN_DUPE_LINES, MIN_DUPE_TOKENS,
};
pub use schema_i18n::{
    locale_json, locale_keys, localize_finding_msg, localize_path_reason, tr, Lang,
};

pub use schema_observed::{
    CanonicalHit, ModuleDecl, ObservedCsProject, ObservedDoc, ObservedFile, ObservedSnapshot,
    ObservedSolution, ObservedTestFile, ReexportRef, ScanError, ScanResult, StateSignal,
    StateSignalKind, OBSERVED_SCANNER_VERSION,
};

pub use schema_types::{
    is_safe_rel_path, is_valid_browser_choice, is_valid_id, is_valid_theme_name,
    normalize_allow_unused_key, normalize_cycle_key, normalize_rel_path, strip_utf8_bom,
    ArchIncludeSpec, ArchSpec, BlockSpec, BlockStatus, CanonicalBlockSpec, CanonicalSeverity,
    CheckFinding, CheckReport, DocSpec, FlowSpec, FlowStep, ForbidPatternSpec, ForbidTagRule,
    LayoutSpec, MatrixCell, MatrixSpec, MetaSpec, ProposalPayload, ProposalSpec, RulesSpec,
    SchemaError, Severity, UnmappedFileMode, ZonePos, ZoneSpec,
};
pub use schema_v2::{
    slugify_mission_id, FlowPerfMeasurement, MissionSpec, PerfReport, PortfolioProjectCard,
    PortfolioReport,
};

impl ArchSpec {
    pub fn from_json_str(raw: &str) -> Result<Self, SchemaError> {
        let spec = Self::from_json_str_raw(raw)?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn from_json_str_raw(raw: &str) -> Result<Self, SchemaError> {
        let clean = strip_utf8_bom(raw);
        let spec: ArchSpec = serde_json::from_str(clean)
            .map_err(|e| SchemaError::new(format!("Ogiltig arch.json: {e}")))?;
        spec.validate_header()?;
        Ok(spec)
    }

    pub fn validate_header(&self) -> Result<(), SchemaError> {
        if self.schema_version != 1 {
            return Err(SchemaError::new(format!(
                "Stödjer bara schema_version == 1 (fick {}).",
                self.schema_version
            )));
        }
        schema_validate::validate_includes(&self.includes)?;
        if self.meta.project.trim().is_empty() {
            return Err(SchemaError::new("meta.project får inte vara tomt."));
        }
        if self.meta.roots.is_empty() || self.meta.roots.iter().any(|r| r.trim().is_empty()) {
            return Err(SchemaError::new(
                "meta.roots måste innehålla minst en giltig rotmapp.",
            ));
        }
        schema_validate::validate_exclude_paths(&self.meta.exclude_paths)?;
        if self.rules.max_file_lines == 0 {
            return Err(SchemaError::new(
                "rules.max_file_lines måste vara större än 0.",
            ));
        }
        schema_validate::validate_forbid_tag_rules(&self.rules.forbid_tag_deps)?;
        schema_validate::validate_rejected_paths(&self.rules.rejected_paths)?;
        schema_validate::validate_allow_duplicate_symbols(&self.rules.allow_duplicate_symbols)?;
        schema_validate::validate_allow_duplicate_pairs(&self.rules.allow_duplicate_pairs)?;
        schema_validate::validate_allow_unused(&self.rules.allow_unused)?;
        schema_validate::validate_ignored_cycles(&self.rules.ignored_cycles)?;
        schema_validate::validate_sql_allowed_tags(&self.rules.sql_allowed_tags)?;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        self.validate_header()?;
        let zone_ids = schema_validate::validate_zones(&self.zones)?;
        let block_ids = schema_validate::validate_blocks(&self.blocks, &zone_ids)?;
        schema_validate::validate_flows(&self.flows, &block_ids)?;
        schema_validate::validate_matrices(&self.matrices, &block_ids)?;
        schema_validate::validate_docs(&self.docs, &block_ids)?;
        schema_canonical::validate_canonical_blocks(&self.canonical_blocks, Some(&block_ids))?;
        Ok(())
    }

    pub fn normalized(&self) -> Self {
        let mut languages: Vec<String> = self.languages_trimmed();
        sort_dedup(&mut languages);

        ArchSpec {
            schema_version: self.schema_version,
            includes: normalize_paths(&self.includes),
            meta: MetaSpec {
                project: self.meta.project.trim().to_string(),
                languages,
                roots: normalize_paths(&self.meta.roots),
                exclude_paths: normalize_paths(&self.meta.exclude_paths),
            },
            rules: RulesSpec {
                max_file_lines: self.rules.max_file_lines,
                allow_cycles: self.rules.allow_cycles,
                unmapped_file_mode: self.rules.unmapped_file_mode,
                forbid_tag_deps: normalize_forbid_tag_rules(&self.rules.forbid_tag_deps),
                rejected_paths: normalize_paths(&self.rules.rejected_paths),
                allow_duplicate_symbols: normalize_trimmed_list(&self.rules.allow_duplicate_symbols),
                allow_duplicate_pairs: normalize_allow_duplicate_pairs(&self.rules.allow_duplicate_pairs),
                allow_unused: normalize_allow_unused(&self.rules.allow_unused),
                ignored_cycles: normalize_ignored_cycles(&self.rules.ignored_cycles),
                sql_allowed_tags: normalize_trimmed_list(&self.rules.sql_allowed_tags),
                forbid_pure_implicit_state: self.rules.forbid_pure_implicit_state,
            },
            zones: normalize_zones(&self.zones),
            blocks: normalize_blocks(&self.blocks),
            flows: normalize_flows(&self.flows),
            matrices: normalize_matrices(&self.matrices),
            docs: normalize_docs(&self.docs),
            canonical_blocks: schema_canonical::normalize_canonical_blocks(&self.canonical_blocks),
        }
    }

    pub fn to_canonical_json(&self) -> Result<String, SchemaError> {
        self.validate()?;
        self.to_canonical_json_unchecked()
    }

    pub fn to_canonical_json_unchecked(&self) -> Result<String, SchemaError> {
        let norm = self.normalized();
        let mut json = serde_json::to_string_pretty(&norm)
            .map_err(|e| SchemaError::new(format!("Kunde inte serialisera arch.json: {e}")))?;
        json.push('\n');
        Ok(json)
    }

    fn languages_trimmed(&self) -> Vec<String> {
        self.meta
            .languages
            .iter()
            .map(|l| l.trim().to_string())
            .collect()
    }
}

impl ArchIncludeSpec {
    pub fn from_json_str(raw: &str) -> Result<Self, SchemaError> {
        let clean = strip_utf8_bom(raw);
        let frag: ArchIncludeSpec = serde_json::from_str(clean)
            .map_err(|e| SchemaError::new(format!("Ogiltigt arch-fragment: {e}")))?;
        frag.validate()?;
        Ok(frag)
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.schema_version != 1 {
            return Err(SchemaError::new(format!(
                "Stödjer bara schema_version == 1 i fragment (fick {}).",
                self.schema_version
            )));
        }
        schema_validate::validate_includes(&self.includes)?;
        schema_validate::validate_exclude_paths(&self.exclude_paths)?;
        schema_validate::validate_forbid_tag_rules(&self.forbid_tag_deps)?;
        schema_validate::validate_rejected_paths(&self.rejected_paths)?;
        schema_validate::validate_allow_duplicate_symbols(&self.allow_duplicate_symbols)?;
        schema_validate::validate_allow_duplicate_pairs(&self.allow_duplicate_pairs)?;
        schema_validate::validate_allow_unused(&self.allow_unused)?;
        schema_validate::validate_ignored_cycles(&self.ignored_cycles)?;
        schema_validate::validate_sql_allowed_tags(&self.sql_allowed_tags)?;
        schema_canonical::validate_canonical_blocks(&self.canonical_blocks, None)?;
        Ok(())
    }

    pub fn normalized(&self) -> Self {
        Self {
            schema_version: self.schema_version,
            includes: normalize_paths(&self.includes),
            exclude_paths: normalize_paths(&self.exclude_paths),
            forbid_tag_deps: normalize_forbid_tag_rules(&self.forbid_tag_deps),
            rejected_paths: normalize_paths(&self.rejected_paths),
            allow_duplicate_symbols: normalize_trimmed_list(&self.allow_duplicate_symbols),
            allow_duplicate_pairs: normalize_allow_duplicate_pairs(&self.allow_duplicate_pairs),
            allow_unused: normalize_allow_unused(&self.allow_unused),
            ignored_cycles: normalize_ignored_cycles(&self.ignored_cycles),
            sql_allowed_tags: normalize_trimmed_list(&self.sql_allowed_tags),
            forbid_pure_implicit_state: self.forbid_pure_implicit_state,
            zones: normalize_zones(&self.zones),
            blocks: normalize_blocks(&self.blocks),
            flows: normalize_flows(&self.flows),
            matrices: normalize_matrices(&self.matrices),
            docs: normalize_docs(&self.docs),
            canonical_blocks: schema_canonical::normalize_canonical_blocks(&self.canonical_blocks),
        }
    }

    pub fn to_canonical_json(&self) -> Result<String, SchemaError> {
        self.validate()?;
        let norm = self.normalized();
        let mut json = serde_json::to_string_pretty(&norm)
            .map_err(|e| SchemaError::new(format!("Kunde inte serialisera arch-fragment: {e}")))?;
        json.push('\n');
        Ok(json)
    }
}

pub fn merge_arch_includes(
    mut root: ArchSpec,
    fragments: &[ArchIncludeSpec],
) -> Result<ArchSpec, SchemaError> {
    root.validate_header()?;
    for frag in fragments {
        frag.validate()?;
        root.meta
            .exclude_paths
            .extend(frag.exclude_paths.iter().cloned());
        root.rules
            .forbid_tag_deps
            .extend(frag.forbid_tag_deps.iter().cloned());
        root.rules
            .rejected_paths
            .extend(frag.rejected_paths.iter().cloned());
        root.rules
            .allow_duplicate_symbols
            .extend(frag.allow_duplicate_symbols.iter().cloned());
        root.rules
            .allow_duplicate_pairs
            .extend(frag.allow_duplicate_pairs.iter().cloned());
        root.rules
            .allow_unused
            .extend(frag.allow_unused.iter().cloned());
        root.rules
            .ignored_cycles
            .extend(frag.ignored_cycles.iter().cloned());
        root.rules
            .sql_allowed_tags
            .extend(frag.sql_allowed_tags.iter().cloned());
        root.rules.forbid_pure_implicit_state |= frag.forbid_pure_implicit_state;
        root.zones.extend(frag.zones.iter().cloned());
        root.blocks.extend(frag.blocks.iter().cloned());
        root.flows.extend(frag.flows.iter().cloned());
        root.matrices.extend(frag.matrices.iter().cloned());
        root.docs.extend(frag.docs.iter().cloned());
        root.canonical_blocks
            .extend(frag.canonical_blocks.iter().cloned());
    }
    root.validate()?;
    Ok(root.normalized())
}

impl ProposalSpec {
    pub fn from_json_str(raw: &str) -> Result<Self, SchemaError> {
        let clean = strip_utf8_bom(raw);
        let spec: ProposalSpec = serde_json::from_str(clean)
            .map_err(|e| SchemaError::new(format!("Ogiltig förslags-JSON: {e}")))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        schema_validate::validate_proposal(self)
    }

    pub fn to_canonical_json(&self) -> Result<String, SchemaError> {
        self.validate()?;
        let mut json = serde_json::to_string_pretty(self)
            .map_err(|e| SchemaError::new(format!("Kunde inte serialisera förslag: {e}")))?;
        json.push('\n');
        Ok(json)
    }
}

impl MissionSpec {
    pub fn from_json_str(raw: &str) -> Result<Self, SchemaError> {
        let clean = strip_utf8_bom(raw);
        let spec: MissionSpec = serde_json::from_str(clean)
            .map_err(|e| SchemaError::new(format!("Ogiltig mission.json: {e}")))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        schema_v2::validate_mission(self)
    }

    pub fn normalized(&self) -> Self {
        schema_v2::normalize_mission(self)
    }

    pub fn to_canonical_json(&self) -> Result<String, SchemaError> {
        self.validate()?;
        let norm = self.normalized();
        let mut json = serde_json::to_string_pretty(&norm)
            .map_err(|e| SchemaError::new(format!("Kunde inte serialisera mission.json: {e}")))?;
        json.push('\n');
        Ok(json)
    }
}

impl PerfReport {
    pub fn from_json_str(raw: &str) -> Result<Self, SchemaError> {
        let clean = strip_utf8_bom(raw);
        let report: PerfReport = serde_json::from_str(clean)
            .map_err(|e| SchemaError::new(format!("Ogiltig perf.json: {e}")))?;
        report.validate()?;
        Ok(report)
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        schema_v2::validate_perf(self)
    }
}

fn sort_dedup(items: &mut Vec<String>) {
    items.sort();
    items.dedup();
}

fn normalize_paths(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = items.iter().map(|p| normalize_rel_path(p)).collect();
    sort_dedup(&mut out);
    out
}

fn normalize_trimmed_list(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = items
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    sort_dedup(&mut out);
    out
}

fn normalize_allow_duplicate_pairs(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = items
        .iter()
        .map(|s| normalize_allow_duplicate_pair_key(s).unwrap_or_else(|| s.trim().to_string()))
        .collect();
    sort_dedup(&mut out);
    out
}

fn normalize_allow_unused(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = items
        .iter()
        .map(|s| normalize_allow_unused_key(s).unwrap_or_else(|| s.trim().to_string()))
        .collect();
    sort_dedup(&mut out);
    out
}

fn normalize_ignored_cycles(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = items
        .iter()
        .map(|s| normalize_cycle_key(s).unwrap_or_else(|| s.trim().to_string()))
        .collect();
    sort_dedup(&mut out);
    out
}

fn normalize_forbid_tag_rules(rules: &[ForbidTagRule]) -> Vec<ForbidTagRule> {
    let mut out: Vec<ForbidTagRule> = rules
        .iter()
        .map(|r| {
            let mut to_tags: Vec<String> = r.to_tags.iter().map(|t| t.trim().to_string()).collect();
            sort_dedup(&mut to_tags);
            ForbidTagRule {
                from_tag: r.from_tag.trim().to_string(),
                to_tags,
                reason: r.reason.trim().to_string(),
            }
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn normalize_zones(zones: &[ZoneSpec]) -> Vec<ZoneSpec> {
    let mut out: Vec<ZoneSpec> = zones
        .iter()
        .map(|z| {
            let mut deps: Vec<String> = z.allowed_deps.iter().map(|d| d.trim().to_string()).collect();
            sort_dedup(&mut deps);
            ZoneSpec {
                id: z.id.trim().to_string(),
                name: z.name.trim().to_string(),
                layer: z.layer,
                allowed_deps: deps,
                display: z.display.as_ref().map(|d| d.trim().to_string()),
            }
        })
        .collect();
    out.sort_by(|a, b| (a.layer, &a.id).cmp(&(b.layer, &b.id)));
    out
}

fn normalize_blocks(blocks: &[BlockSpec]) -> Vec<BlockSpec> {
    let mut out: Vec<BlockSpec> = blocks
        .iter()
        .map(|b| {
            let mut tags: Vec<String> = b.tags.iter().map(|t| t.trim().to_string()).collect();
            sort_dedup(&mut tags);
            let mut symbols: Vec<String> = b.symbols.iter().map(|s| s.trim().to_string()).collect();
            sort_dedup(&mut symbols);
            BlockSpec {
                id: b.id.trim().to_string(),
                zone: b.zone.trim().to_string(),
                status: b.status,
                tags,
                summary: b.summary.trim().to_string(),
                paths: normalize_paths(&b.paths),
                facade: b.facade.as_ref().map(|f| normalize_rel_path(f)),
                symbols,
            }
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn normalize_flows(flows: &[FlowSpec]) -> Vec<FlowSpec> {
    // Bevarar ordningen i flow.steps eftersom det är en meningsbärande sekvens.
    let mut out = flows.to_vec();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn normalize_matrices(matrices: &[MatrixSpec]) -> Vec<MatrixSpec> {
    // Bevarar ordningen i matrix.rows/cols eftersom de är meningsbärande sekvenser.
    let mut out = matrices.to_vec();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn normalize_docs(docs: &[DocSpec]) -> Vec<DocSpec> {
    let mut out: Vec<DocSpec> = docs
        .iter()
        .map(|d| {
            let mut blocks: Vec<String> = d.blocks.iter().map(|b| b.trim().to_string()).collect();
            sort_dedup(&mut blocks);
            let mut tags: Vec<String> = d.tags.iter().map(|t| t.trim().to_string()).collect();
            sort_dedup(&mut tags);
            DocSpec {
                id: d.id.trim().to_string(),
                path: normalize_rel_path(&d.path),
                title: d.title.trim().to_string(),
                summary: d.summary.trim().to_string(),
                blocks,
                tags,
            }
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}
