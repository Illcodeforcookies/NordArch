use nordarch::agent_format::{
    format_patch_result, format_proposal_written, FormatOptions, OutputLang, DEFAULT_MAX_TOKENS,
};
use nordarch::analyzer::{
    apply_allow_duplicate_pair_toggle, apply_allow_unused_toggle, apply_block_add,
    apply_block_update, apply_drift_approve_file, apply_drift_reject_file,
    apply_exclude_path_toggle, apply_matrix_set, apply_proposal, BlockAddInput, BlockUpdateInput,
    MatrixSetInput, PatchResult,
};
use nordarch::schema::{is_valid_id, BlockSpec, BlockStatus, ProposalPayload, ProposalSpec};
use nordarch::storage::{
    append_block_learning_md, delete_proposal, load_arch_spec_in_root, load_proposal,
    mutate_arch_atomic_in_root, write_proposal_atomic,
};
use std::path::{Path, PathBuf};

#[derive(Default)]
struct WriteFlags {
    root: Option<PathBuf>,
    arch: Option<PathBuf>,
    proposals: Option<PathBuf>,
    json: bool,
    max_tokens: Option<usize>,
    lang: Option<OutputLang>,
    id: Option<String>,
    block_id: Option<String>,
    zone: Option<String>,
    status: Option<BlockStatus>,
    summary: Option<String>,
    paths: Vec<String>,
    has_paths: bool,
    add_paths: Vec<String>,
    tags: Option<Vec<String>>,
    facade: Option<String>,
    clear_facade: bool,
    symbols: Option<Vec<String>>,
    block: Option<String>,
    proposal: Option<String>,
    matrix: Option<String>,
    cell: Option<String>,
    name: Option<String>,
    row: Option<String>,
    col: Option<String>,
    expect: Option<String>,
    owner: Option<String>,
    test: Option<String>,
    path: Option<String>,
    reason: Option<String>,
    author: Option<String>,
    rule: Option<String>,
    doc: Option<String>,
    allow_dup: Option<String>,
}

pub(crate) fn run_write_command(args: &[String]) -> Result<i32, String> {
    let domain = args[0].as_str();
    let sub = args
        .get(1)
        .filter(|s| !s.starts_with('-'))
        .map(String::as_str)
        .ok_or_else(|| format!("Saknar underkommando för `{domain}`. Kör `nordarch --help`."))?;

    let (positional, f) = parse_write_flags(&args[2..])?;
    let project_root = f.root.clone().unwrap_or_else(|| PathBuf::from("."));
    let arch_path = f
        .arch
        .clone()
        .unwrap_or_else(|| project_root.join("docs").join("arch.json"));
    let proposals_dir = f
        .proposals
        .clone()
        .unwrap_or_else(|| project_root.join(".nordarch").join("proposals"));
    let opts = FormatOptions {
        max_tokens: f.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS),
        json: f.json,
        lang: f.lang.unwrap_or(OutputLang::En),
    };

    match (domain, sub) {
        ("block", "add") => {
            let id = take_id(&f.id, positional.first(), "block add")?;
            let zone = req_flag(f.zone.clone(), "--zone")?;
            let summary = req_flag(f.summary.clone(), "--summary")?;
            let input = BlockAddInput {
                id,
                zone,
                status: f.status,
                summary,
                paths: f.paths,
                tags: f.tags.unwrap_or_default(),
                facade: f.facade,
                symbols: f.symbols.unwrap_or_default(),
            };
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_block_add(spec, &input).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        ("block", "update") => {
            let id = take_id(&f.id, positional.first(), "block update")?;
            let mut add_paths = f.add_paths;
            if f.has_paths {
                add_paths.extend(f.paths);
            }
            let input = BlockUpdateInput {
                id,
                zone: f.zone,
                status: f.status,
                summary: f.summary,
                add_paths,
                tags: f.tags,
                facade: f.facade,
                clear_facade: f.clear_facade,
                symbols: f.symbols,
            };
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_block_update(spec, &input).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        ("drift", "approve") => {
            if let Some(prop_id) = f.proposal.as_deref() {
                if !positional.is_empty() {
                    return Err("Kombinera inte --proposal med filargument.".to_string());
                }
                return approve_proposal(&project_root, &arch_path, &proposals_dir, prop_id, &opts);
            }
            if f.block.is_none()
                && f.path.is_none()
                && positional.len() == 1
                && is_proposal_arg(&proposals_dir, &positional[0])
            {
                return approve_proposal(
                    &project_root,
                    &arch_path,
                    &proposals_dir,
                    &positional[0],
                    &opts,
                );
            }
            let file_path = positional
                .first()
                .cloned()
                .or(f.path)
                .ok_or_else(|| "Ange <fil> eller --proposal <id> för `drift approve`.".to_string())?;
            let block_id = req_flag(f.block.clone(), "--block")?;
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_drift_approve_file(spec, &file_path, &block_id).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        ("drift", "reject") => {
            if let Some(prop_id) = f.proposal.as_deref() {
                if !positional.is_empty() {
                    return Err("Kombinera inte --proposal med filargument.".to_string());
                }
                delete_proposal(&proposals_dir, prop_id).map_err(|e| e.to_string())?;
                let res = PatchResult {
                    action: "proposal_reject".to_string(),
                    target: prop_id.trim().to_string(),
                    detail: "deleted".to_string(),
                    changed: true,
                };
                println!("{}", format_patch_result(&res, &opts));
                return Ok(0);
            }
            let file_path = positional
                .first()
                .cloned()
                .or(f.path)
                .ok_or_else(|| "Ange <fil> eller --proposal <id> för `drift reject`.".to_string())?;
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_drift_reject_file(spec, &file_path).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        ("matrix", "set") => {
            let matrix = f
                .matrix
                .clone()
                .or_else(|| positional.first().cloned())
                .ok_or_else(|| "Ange <matrix> eller --matrix <id>.".to_string())?;
            let cell = f
                .cell
                .clone()
                .or_else(|| positional.get(1).cloned())
                .ok_or_else(|| "Ange <rad:kolumn> eller --cell <rad:kolumn>.".to_string())?;
            let expect = req_flag(f.expect.clone(), "--expect")?;
            let owner = req_flag(f.owner.clone(), "--owner")?;
            let input = MatrixSetInput {
                matrix,
                name: f.name,
                cell,
                row: f.row,
                col: f.col,
                expect,
                owner,
                test: f.test,
            };
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_matrix_set(spec, &input).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        ("proposal", "add") => {
            let (id, payload) = resolve_proposal_add(&positional, &f, &proposals_dir)?;
            let proposal = ProposalSpec {
                schema_version: 1,
                id,
                author: f.author,
                reason: f.reason.unwrap_or_default(),
                payload,
            };
            let spec =
                load_arch_spec_in_root(&project_root, &arch_path).map_err(|e| e.to_string())?;
            let _ = apply_proposal(&spec, &proposal).map_err(|e| e.to_string())?;
            let written_path =
                write_proposal_atomic(&proposals_dir, &proposal).map_err(|e| e.to_string())?;
            println!(
                "{}",
                format_proposal_written(&proposal, &written_path.display().to_string(), &opts)
            );
            Ok(0)
        }
        ("cleanup", "allow") | ("cleanup", "restore") => {
            let allow = sub == "allow";
            let key = positional
                .first()
                .cloned()
                .or(f.path.clone())
                .or(f.id.clone())
                .ok_or_else(|| format!("Ange <nyckel> för `cleanup {sub}`."))?;
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_allow_unused_toggle(spec, &key, allow).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        ("dupes", "allow") | ("dupes", "restore") => {
            let allow = sub == "allow";
            let key = positional
                .first()
                .cloned()
                .or(f.path.clone())
                .or(f.id.clone())
                .ok_or_else(|| format!("Ange <nyckel> för `dupes {sub}`."))?;
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_allow_duplicate_pair_toggle(spec, &key, allow).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        ("exclude", "add") | ("exclude", "remove") => {
            let exclude = sub == "add";
            let pattern = positional
                .first()
                .cloned()
                .or(f.path.clone())
                .ok_or_else(|| format!("Ange <mönster> för `exclude {sub}`."))?;
            let res = mutate_arch_atomic_in_root(&project_root, &arch_path, |spec| {
                apply_exclude_path_toggle(spec, &pattern, exclude).map_err(|e| e.to_string())
            })
            .map_err(|e| e.to_string())?;
            println!("{}", format_patch_result(&res, &opts));
            Ok(0)
        }
        _ => Err(format!(
            "Okänt skrivkommando: `{domain} {sub}`. Kör `nordarch --help`."
        )),
    }
}

fn approve_proposal(
    project_root: &Path,
    arch_path: &Path,
    proposals_dir: &Path,
    prop_id: &str,
    opts: &FormatOptions,
) -> Result<i32, String> {
    let proposal = load_proposal(proposals_dir, prop_id).map_err(|e| e.to_string())?;
    let res = mutate_arch_atomic_in_root(project_root, arch_path, |spec| {
        apply_proposal(spec, &proposal).map_err(|e| e.to_string())
    })
    .map_err(|e| e.to_string())?;
    if let ProposalPayload::LearningAdd { block, rule, doc_path } = &proposal.payload {
        append_block_learning_md(project_root, block, rule, doc_path.as_deref())
            .map_err(|e| e.to_string())?;
    }
    delete_proposal(proposals_dir, prop_id).map_err(|e| e.to_string())?;
    println!("{}", format_patch_result(&res, opts));
    Ok(0)
}

fn is_proposal_arg(proposals_dir: &Path, arg: &str) -> bool {
    let trimmed = arg.trim();
    if !is_valid_id(trimmed) || trimmed != arg {
        return false;
    }
    proposals_dir.join(format!("{trimmed}.json")).is_file()
        || (!trimmed.contains('.') && !trimmed.contains('/') && !trimmed.contains('\\'))
}

fn resolve_proposal_add(
    positional: &[String],
    f: &WriteFlags,
    proposals_dir: &Path,
) -> Result<(String, ProposalPayload), String> {
    match positional.first().map(String::as_str) {
        Some("allow-dup") => {
            let symbol = positional
                .get(1)
                .cloned()
                .or_else(|| f.allow_dup.clone())
                .ok_or_else(|| "Ange <symbol> för `proposal add allow-dup <symbol>`.".to_string())?;
            let id = pick_proposal_id(f.id.clone(), proposals_dir, "allow_dup", &symbol);
            return Ok((id, ProposalPayload::AllowDuplicate { symbol }));
        }
        Some("learning") => {
            let block = positional
                .get(1)
                .cloned()
                .or_else(|| f.block.clone())
                .ok_or_else(|| "Ange <block> för `proposal add learning <block> --rule \"...\"`.".to_string())?;
            let rule = req_flag(f.rule.clone(), "--rule")?;
            let id = pick_proposal_id(f.id.clone(), proposals_dir, "learning", &block);
            return Ok((id, ProposalPayload::LearningAdd { block, rule, doc_path: f.doc.clone() }));
        }
        _ => {}
    }
    if let Some(symbol) = &f.allow_dup {
        let id = pick_proposal_id(f.id.clone().or_else(|| positional.first().cloned()), proposals_dir, "allow_dup", symbol);
        return Ok((id, ProposalPayload::AllowDuplicate { symbol: symbol.clone() }));
    }
    if let (Some(block), Some(rule)) = (&f.block, &f.rule) {
        let id = pick_proposal_id(f.id.clone().or_else(|| positional.first().cloned()), proposals_dir, "learning", block);
        return Ok((id, ProposalPayload::LearningAdd { block: block.clone(), rule: rule.clone(), doc_path: f.doc.clone() }));
    }
    Ok((take_id(&f.id, positional.first(), "proposal add")?, build_proposal_payload(f)?))
}

fn pick_proposal_id(explicit: Option<String>, proposals_dir: &Path, prefix: &str, raw: &str) -> String {
    if let Some(id) = explicit {
        return id;
    }
    let mut part = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            part.push(ch);
        } else if !part.ends_with('_') && !part.is_empty() {
            part.push('_');
        }
        if part.len() >= 56 {
            break;
        }
    }
    let part = part.trim_matches('_');
    let base = format!("{prefix}_{}", if part.is_empty() { "item" } else { part });
    let mut clean: String = base.chars().take(70).collect();
    if clean.is_empty() || !is_valid_id(&clean) {
        clean = "proposal".to_string();
    }
    if !proposals_dir.join(format!("{clean}.json")).exists() {
        return clean;
    }
    for n in 2..=9999 {
        let cand = format!("{clean}_{n}");
        if !proposals_dir.join(format!("{cand}.json")).exists() {
            return cand;
        }
    }
    format!("{clean}_next")
}

fn build_proposal_payload(f: &WriteFlags) -> Result<ProposalPayload, String> {
    if let (Some(path), Some(block)) = (&f.path, &f.block) {
        return Ok(ProposalPayload::DriftMap {
            path: path.clone(),
            block: block.clone(),
        });
    }
    if let (Some(matrix), Some(cell)) = (&f.matrix, &f.cell) {
        return Ok(ProposalPayload::MatrixSet {
            matrix: matrix.clone(),
            name: f.name.clone(),
            cell: cell.clone(),
            row: f.row.clone(),
            col: f.col.clone(),
            expect: req_flag(f.expect.clone(), "--expect")?,
            owner: req_flag(f.owner.clone(), "--owner")?,
            test: f.test.clone(),
        });
    }
    if let Some(block_id) = &f.block_id {
        return Ok(ProposalPayload::BlockAdd {
            block: BlockSpec {
                id: block_id.clone(),
                zone: req_flag(f.zone.clone(), "--zone")?,
                status: f.status.unwrap_or(BlockStatus::Planned),
                tags: f.tags.clone().unwrap_or_default(),
                summary: req_flag(f.summary.clone(), "--summary")?,
                paths: f.paths.clone(),
                facade: f.facade.clone(),
                symbols: f.symbols.clone().unwrap_or_default(),
            },
        });
    }
    Err("Ange förslagstyp via `allow-dup <symbol>`, `learning <block> --rule`, --path + --block, --block-id + --zone + --summary, eller --matrix + --cell + --expect + --owner.".to_string())
}

fn parse_write_flags(args: &[String]) -> Result<(Vec<String>, WriteFlags), String> {
    let mut positional = Vec::new();
    let mut f = WriteFlags::default();
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--json" => f.json = true,
            "--clear-facade" => f.clear_facade = true,
            "--root" => f.root = Some(PathBuf::from(next_val(args, &mut i, arg)?)),
            "--arch" => f.arch = Some(PathBuf::from(next_val(args, &mut i, arg)?)),
            "--proposals" => f.proposals = Some(PathBuf::from(next_val(args, &mut i, arg)?)),
            "--lang" => f.lang = Some(OutputLang::from_flag(&next_val(args, &mut i, arg)?)?),
            "--max-tokens" => {
                let raw = next_val(args, &mut i, arg)?;
                let parsed: usize = raw.parse().map_err(|_| format!("Ogiltigt heltal: '{raw}'"))?;
                if parsed == 0 {
                    return Err("--max-tokens måste vara större än 0.".to_string());
                }
                f.max_tokens = Some(parsed);
            }
            "--id" => f.id = Some(next_val(args, &mut i, arg)?),
            "--block-id" => f.block_id = Some(next_val(args, &mut i, arg)?),
            "--zone" => f.zone = Some(next_val(args, &mut i, arg)?),
            "--status" => f.status = Some(parse_status(&next_val(args, &mut i, arg)?)?),
            "--summary" => f.summary = Some(next_val(args, &mut i, arg)?),
            "--paths" => {
                f.has_paths = true;
                f.paths = split_csv(&next_val(args, &mut i, arg)?);
            }
            "--add-path" => f.add_paths.push(next_val(args, &mut i, arg)?),
            "--tags" => f.tags = Some(split_csv(&next_val(args, &mut i, arg)?)),
            "--facade" => f.facade = Some(next_val(args, &mut i, arg)?),
            "--symbols" => f.symbols = Some(split_csv(&next_val(args, &mut i, arg)?)),
            "--block" => f.block = Some(next_val(args, &mut i, arg)?),
            "--proposal" => f.proposal = Some(next_val(args, &mut i, arg)?),
            "--matrix" => f.matrix = Some(next_val(args, &mut i, arg)?),
            "--cell" => f.cell = Some(next_val(args, &mut i, arg)?),
            "--name" => f.name = Some(next_val(args, &mut i, arg)?),
            "--row" => f.row = Some(next_val(args, &mut i, arg)?),
            "--col" => f.col = Some(next_val(args, &mut i, arg)?),
            "--expect" => f.expect = Some(next_val(args, &mut i, arg)?),
            "--owner" => f.owner = Some(next_val(args, &mut i, arg)?),
            "--test" => f.test = Some(next_val(args, &mut i, arg)?),
            "--path" => f.path = Some(next_val(args, &mut i, arg)?),
            "--reason" => f.reason = Some(next_val(args, &mut i, arg)?),
            "--author" => f.author = Some(next_val(args, &mut i, arg)?),
            "--rule" => f.rule = Some(next_val(args, &mut i, arg)?),
            "--doc" => f.doc = Some(next_val(args, &mut i, arg)?),
            "--allow-dup" => f.allow_dup = Some(next_val(args, &mut i, arg)?),
            other if other.starts_with('-') => {
                return Err(format!("Okänd flagga: '{other}'. Kör `nordarch --help`."));
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    Ok((positional, f))
}

fn next_val(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("Flaggan {flag} kräver ett värde."))
}

fn parse_status(raw: &str) -> Result<BlockStatus, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "planned" => Ok(BlockStatus::Planned),
        "active" => Ok(BlockStatus::Active),
        "deprecated" => Ok(BlockStatus::Deprecated),
        other => Err(format!("Ogiltig status '{other}' (välj planned, active eller deprecated).")),
    }
}

fn split_csv(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn take_id(flag: &Option<String>, pos: Option<&String>, ctx: &str) -> Result<String, String> {
    flag.clone()
        .or_else(|| pos.cloned())
        .ok_or_else(|| format!("Saknar --id för `{ctx}`."))
}

fn req_flag(val: Option<String>, name: &str) -> Result<String, String> {
    val.ok_or_else(|| format!("Flaggan {name} krävs."))
}
