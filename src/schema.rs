#[path = "schema_types.rs"]
mod schema_types;
#[path = "schema_validate.rs"]
mod schema_validate;

pub use schema_types::{
    is_safe_rel_path, is_valid_id, normalize_rel_path, strip_utf8_bom, ArchSpec, BlockSpec,
    BlockStatus, CheckFinding, CheckReport, DocSpec, FlowSpec, FlowStep, ForbidTagRule, LayoutSpec,
    MatrixCell, MatrixSpec, MetaSpec, ModuleDecl, ObservedDoc, ObservedFile, ObservedSnapshot,
    ProposalPayload, ProposalSpec, ReexportRef, RulesSpec, ScanError, ScanResult, SchemaError,
    Severity, UnmappedFileMode, ZonePos, ZoneSpec, OBSERVED_SCANNER_VERSION,
};

impl ArchSpec {
    pub fn from_json_str(raw: &str) -> Result<Self, SchemaError> {
        let clean = strip_utf8_bom(raw);
        let spec: ArchSpec = serde_json::from_str(clean)
            .map_err(|e| SchemaError::new(format!("Ogiltig arch.json: {e}")))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.schema_version != 1 {
            return Err(SchemaError::new(format!(
                "Stödjer bara schema_version == 1 (fick {}).",
                self.schema_version
            )));
        }
        if self.meta.project.trim().is_empty() {
            return Err(SchemaError::new("meta.project får inte vara tomt."));
        }
        if self.meta.roots.is_empty() || self.meta.roots.iter().any(|r| r.trim().is_empty()) {
            return Err(SchemaError::new(
                "meta.roots måste innehålla minst en giltig rotmapp.",
            ));
        }
        if self.rules.max_file_lines == 0 {
            return Err(SchemaError::new(
                "rules.max_file_lines måste vara större än 0.",
            ));
        }
        for rule in &self.rules.forbid_tag_deps {
            if rule.from_tag.trim().is_empty()
                || rule.to_tags.is_empty()
                || rule.to_tags.iter().any(|t| t.trim().is_empty())
            {
                return Err(SchemaError::new(
                    "forbid_tag_deps kräver giltig from_tag och minst en to_tag.",
                ));
            }
        }

        let zone_ids = schema_validate::validate_zones(&self.zones)?;
        let block_ids = schema_validate::validate_blocks(&self.blocks, &zone_ids)?;
        schema_validate::validate_flows(&self.flows, &block_ids)?;
        schema_validate::validate_matrices(&self.matrices, &block_ids)?;
        schema_validate::validate_docs(&self.docs, &block_ids)?;
        schema_validate::validate_rejected_paths(&self.rules.rejected_paths)?;
        Ok(())
    }

    pub fn normalized(&self) -> Self {
        let mut includes: Vec<String> = self
            .includes
            .iter()
            .map(|p| normalize_rel_path(p))
            .collect();
        sort_dedup(&mut includes);

        let mut languages: Vec<String> = self.languages_trimmed();
        sort_dedup(&mut languages);

        let mut roots: Vec<String> = self
            .meta
            .roots
            .iter()
            .map(|r| normalize_rel_path(r))
            .collect();
        sort_dedup(&mut roots);

        let mut forbid_tag_deps: Vec<ForbidTagRule> = self
            .rules
            .forbid_tag_deps
            .iter()
            .map(|r| {
                let mut to_tags: Vec<String> =
                    r.to_tags.iter().map(|t| t.trim().to_string()).collect();
                sort_dedup(&mut to_tags);
                ForbidTagRule {
                    from_tag: r.from_tag.trim().to_string(),
                    to_tags,
                    reason: r.reason.trim().to_string(),
                }
            })
            .collect();
        forbid_tag_deps.sort();
        forbid_tag_deps.dedup();

        let mut rejected_paths: Vec<String> = self
            .rules
            .rejected_paths
            .iter()
            .map(|p| normalize_rel_path(p))
            .collect();
        sort_dedup(&mut rejected_paths);

        let mut zones: Vec<ZoneSpec> = self
            .zones
            .iter()
            .map(|z| {
                let mut deps: Vec<String> =
                    z.allowed_deps.iter().map(|d| d.trim().to_string()).collect();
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
        zones.sort_by(|a, b| (a.layer, &a.id).cmp(&(b.layer, &b.id)));

        let mut blocks: Vec<BlockSpec> = self
            .blocks
            .iter()
            .map(|b| {
                let mut tags: Vec<String> = b.tags.iter().map(|t| t.trim().to_string()).collect();
                sort_dedup(&mut tags);
                let mut paths: Vec<String> =
                    b.paths.iter().map(|p| normalize_rel_path(p)).collect();
                sort_dedup(&mut paths);
                let mut symbols: Vec<String> =
                    b.symbols.iter().map(|s| s.trim().to_string()).collect();
                sort_dedup(&mut symbols);
                BlockSpec {
                    id: b.id.trim().to_string(),
                    zone: b.zone.trim().to_string(),
                    status: b.status,
                    tags,
                    summary: b.summary.trim().to_string(),
                    paths,
                    facade: b.facade.as_ref().map(|f| normalize_rel_path(f)),
                    symbols,
                }
            })
            .collect();
        blocks.sort_by(|a, b| a.id.cmp(&b.id));

        // Bevarar ordningen i flow.steps och matrix.rows/cols eftersom de är meningsbärande sekvenser.
        let mut flows: Vec<FlowSpec> = self.flows.clone();
        flows.sort_by(|a, b| a.id.cmp(&b.id));

        let mut matrices: Vec<MatrixSpec> = self.matrices.clone();
        matrices.sort_by(|a, b| a.id.cmp(&b.id));

        let mut docs: Vec<DocSpec> = self
            .docs
            .iter()
            .map(|d| {
                let mut blocks: Vec<String> =
                    d.blocks.iter().map(|b| b.trim().to_string()).collect();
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
        docs.sort_by(|a, b| a.id.cmp(&b.id));

        ArchSpec {
            schema_version: self.schema_version,
            includes,
            meta: MetaSpec {
                project: self.meta.project.trim().to_string(),
                languages,
                roots,
            },
            rules: RulesSpec {
                max_file_lines: self.rules.max_file_lines,
                allow_cycles: self.rules.allow_cycles,
                unmapped_file_mode: self.rules.unmapped_file_mode,
                forbid_tag_deps,
                rejected_paths,
            },
            zones,
            blocks,
            flows,
            matrices,
            docs,
        }
    }

    pub fn to_canonical_json(&self) -> Result<String, SchemaError> {
        self.validate()?;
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

fn sort_dedup(items: &mut Vec<String>) {
    items.sort();
    items.dedup();
}
