use super::analyzer_init::generate_initial_arch;
use super::analyzer_types::InitDiscovery;
use crate::schema::{strip_utf8_bom, ArchSpec};
use serde::{Deserialize, Serialize};

const AGENTS_SETUP_START: &str = "<!-- nordarch:setup:start -->";
const AGENTS_SETUP_END: &str = "<!-- nordarch:setup:end -->";
const ARCH_JSON_REL_PATH: &str = "docs/arch.json";
const AGENTS_MD_REL_PATH: &str = "AGENTS.md";
const HOOK_REL_PATH: &str = ".agents/hooks/nordarch-check.ps1";
const HOOKS_JSON_REL_PATH: &str = ".agents/hooks.json";
const PRE_COMMIT_REL_PATH: &str = ".githooks/pre-commit";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SetupStepStatus {
    Create,
    Update,
    Keep,
    Overwrite,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SetupFileAction {
    pub path: String,
    pub status: SetupStepStatus,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupExistingState {
    pub arch_exists: bool,
    pub agents_md: Option<String>,
    pub hook_exists: bool,
    pub hooks_json_exists: bool,
    pub pre_commit_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SetupPlan {
    pub project: String,
    pub arch_spec: ArchSpec,
    pub actions: Vec<SetupFileAction>,
}

pub fn plan_project_setup(
    discovery: &InitDiscovery,
    existing: &SetupExistingState,
    sv: bool,
    force: bool,
) -> SetupPlan {
    plan_project_setup_with_hooks(discovery, existing, sv, force, false)
}

pub fn plan_project_setup_with_hooks(
    discovery: &InitDiscovery,
    existing: &SetupExistingState,
    sv: bool,
    force: bool,
    include_hooks: bool,
) -> SetupPlan {
    let arch_spec = generate_initial_arch(discovery, sv);
    let project = arch_spec.meta.project.clone();

    let mut actions = vec![
        plan_arch_action(existing.arch_exists, sv, force),
        plan_agents_action(&project, existing.agents_md.as_deref(), sv, force),
        plan_hook_action(existing.hook_exists, sv, force),
    ];
    if include_hooks {
        actions.push(plan_hooks_json_action(existing.hooks_json_exists, sv, force));
        actions.push(plan_pre_commit_action(existing.pre_commit_exists, sv, force));
    }

    SetupPlan {
        project,
        arch_spec,
        actions,
    }
}

fn plan_arch_action(arch_exists: bool, sv: bool, force: bool) -> SetupFileAction {
    let (status, description) = if !arch_exists {
        (
            SetupStepStatus::Create,
            if sv {
                "Skapa arkitekturkarta (docs/arch.json)"
            } else {
                "Create architecture map (docs/arch.json)"
            },
        )
    } else if force {
        (
            SetupStepStatus::Overwrite,
            if sv {
                "Skriv över befintlig arkitekturkarta (--force)"
            } else {
                "Overwrite existing architecture map (--force)"
            },
        )
    } else {
        (
            SetupStepStatus::Keep,
            if sv {
                "Behåll befintlig arkitekturkarta"
            } else {
                "Keep existing architecture map"
            },
        )
    };

    SetupFileAction {
        path: ARCH_JSON_REL_PATH.to_string(),
        status,
        description: description.to_string(),
        content: None,
    }
}

fn plan_agents_action(
    project: &str,
    existing_md: Option<&str>,
    sv: bool,
    force: bool,
) -> SetupFileAction {
    let block = render_agents_block(sv);
    match existing_md {
        None => {
            let content = format!("# AGENTS.md — {project}\n\n{block}\n");
            SetupFileAction {
                path: AGENTS_MD_REL_PATH.to_string(),
                status: SetupStepStatus::Create,
                description: if sv {
                    "Skapa AGENTS.md med NordArch-instruktioner"
                } else {
                    "Create AGENTS.md with NordArch instructions"
                }
                .to_string(),
                content: Some(content),
            }
        }
        Some(raw) => {
            let clean = strip_utf8_bom(raw);
            if let Some((start_idx, end_idx)) = find_marker_span(clean) {
                if !force {
                    return SetupFileAction {
                        path: AGENTS_MD_REL_PATH.to_string(),
                        status: SetupStepStatus::Keep,
                        description: if sv {
                            "Behåll befintligt NordArch-block i AGENTS.md"
                        } else {
                            "Keep existing NordArch block in AGENTS.md"
                        }
                        .to_string(),
                        content: None,
                    };
                }
                let mut updated = String::with_capacity(clean.len() + block.len());
                updated.push_str(&clean[..start_idx]);
                updated.push_str(&block);
                updated.push_str(&clean[end_idx..]);
                if !updated.ends_with('\n') {
                    updated.push('\n');
                }
                return SetupFileAction {
                    path: AGENTS_MD_REL_PATH.to_string(),
                    status: SetupStepStatus::Overwrite,
                    description: if sv {
                        "Uppdatera NordArch-blocket i AGENTS.md (--force)"
                    } else {
                        "Update NordArch block in AGENTS.md (--force)"
                    }
                    .to_string(),
                    content: Some(updated),
                };
            }

            let trimmed = clean.trim_end();
            let updated = if trimmed.is_empty() {
                format!("{block}\n")
            } else {
                format!("{trimmed}\n\n{block}\n")
            };
            SetupFileAction {
                path: AGENTS_MD_REL_PATH.to_string(),
                status: SetupStepStatus::Update,
                description: if sv {
                    "Lägg till NordArch-sektion i befintlig AGENTS.md"
                } else {
                    "Append NordArch section to existing AGENTS.md"
                }
                .to_string(),
                content: Some(updated),
            }
        }
    }
}

fn plan_hook_action(hook_exists: bool, sv: bool, force: bool) -> SetupFileAction {
    let hook_content = if sv {
        "& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw \"Arkitekturkontroll misslyckades!\" }\n& nordarch guard --changed --lang sv; if ($LASTEXITCODE -ne 0) { throw \"Skrivvakt (canonical_blocks) blockerade ändringen!\" }\n& nordarch dupes --lang sv\n"
    } else {
        "& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw \"Architecture check failed!\" }\n& nordarch guard --changed --lang en; if ($LASTEXITCODE -ne 0) { throw \"Write guard (canonical_blocks) blocked changes!\" }\n& nordarch dupes --lang en\n"
    };

    if !hook_exists {
        SetupFileAction {
            path: HOOK_REL_PATH.to_string(),
            status: SetupStepStatus::Create,
            description: if sv {
                "Skapa kvalitetshook (nordarch check --strict)"
            } else {
                "Create quality hook (nordarch check --strict)"
            }
            .to_string(),
            content: Some(hook_content.to_string()),
        }
    } else if force {
        SetupFileAction {
            path: HOOK_REL_PATH.to_string(),
            status: SetupStepStatus::Overwrite,
            description: if sv {
                "Skriv över kvalitetshook (--force)"
            } else {
                "Overwrite quality hook (--force)"
            }
            .to_string(),
            content: Some(hook_content.to_string()),
        }
    } else {
        SetupFileAction {
            path: HOOK_REL_PATH.to_string(),
            status: SetupStepStatus::Keep,
            description: if sv {
                "Behåll befintlig kvalitetshook"
            } else {
                "Keep existing quality hook"
            }
            .to_string(),
            content: None,
        }
    }
}

fn plan_hooks_json_action(exists: bool, sv: bool, force: bool) -> SetupFileAction {
    let lang_flag = if sv { "sv" } else { "en" };
    let content = format!(
        concat!(
            "{{\n",
            "  \"nordarch-canonical-guard\": {{\n",
            "    \"PreToolUse\": [\n",
            "      {{\n",
            "        \"matcher\": \"write_file|edit_file\",\n",
            "        \"hooks\": [\n",
            "          {{\n",
            "            \"type\": \"command\",\n",
            "            \"command\": \"nordarch guard --hook-stdin --lang {lang}\",\n",
            "            \"timeout\": 10\n",
            "          }}\n",
            "        ]\n",
            "      }}\n",
            "    ]\n",
            "  }},\n",
            "  \"nordarch-quality-on-stop\": {{\n",
            "    \"Stop\": [\n",
            "      {{\n",
            "        \"type\": \"command\",\n",
            "        \"command\": \"powershell -NoProfile -ExecutionPolicy Bypass -File .agents\\\\hooks\\\\nordarch-check.ps1\",\n",
            "        \"timeout\": 120\n",
            "      }}\n",
            "    ]\n",
            "  }}\n",
            "}}\n"
        ),
        lang = lang_flag
    );
    simple_file_action(
        HOOKS_JSON_REL_PATH,
        exists,
        force,
        content,
        if sv {
            "Skapa .agents/hooks.json (direkt nordarch guard --hook-stdin + Stop-hook)"
        } else {
            "Create .agents/hooks.json (direct nordarch guard --hook-stdin + Stop hook)"
        },
        if sv {
            "Skriv över .agents/hooks.json (--force)"
        } else {
            "Overwrite .agents/hooks.json (--force)"
        },
        if sv {
            "Behåll befintlig .agents/hooks.json"
        } else {
            "Keep existing .agents/hooks.json"
        },
    )
}

fn plan_pre_commit_action(exists: bool, sv: bool, force: bool) -> SetupFileAction {
    let lang_flag = if sv { "sv" } else { "en" };
    let content = format!(
        concat!(
            "#!/usr/bin/env sh\n",
            "set -e\n",
            "BASE_REF=\"HEAD\"\n",
            "if git rev-parse --verify --quiet main >/dev/null 2>&1; then\n",
            "  BASE_REF=\"main\"\n",
            "fi\n",
            "nordarch guard --changed --base \"$BASE_REF\" --lang {lang}\n",
            "nordarch diff --base \"$BASE_REF\" --strict --lang {lang}\n",
            "nordarch check --strict --lang {lang}\n"
        ),
        lang = lang_flag
    );
    simple_file_action(
        PRE_COMMIT_REL_PATH,
        exists,
        force,
        content,
        if sv {
            "Skapa .githooks/pre-commit (guard --changed + diff --strict + check --strict)"
        } else {
            "Create .githooks/pre-commit (guard --changed + diff --strict + check --strict)"
        },
        if sv {
            "Skriv över .githooks/pre-commit (--force)"
        } else {
            "Overwrite .githooks/pre-commit (--force)"
        },
        if sv {
            "Behåll befintlig .githooks/pre-commit"
        } else {
            "Keep existing .githooks/pre-commit"
        },
    )
}

fn simple_file_action(
    path: &str,
    exists: bool,
    force: bool,
    content: String,
    create_desc: &str,
    overwrite_desc: &str,
    keep_desc: &str,
) -> SetupFileAction {
    let (status, description, payload) = if !exists {
        (SetupStepStatus::Create, create_desc, Some(content))
    } else if force {
        (SetupStepStatus::Overwrite, overwrite_desc, Some(content))
    } else {
        (SetupStepStatus::Keep, keep_desc, None)
    };
    SetupFileAction {
        path: path.to_string(),
        status,
        description: description.to_string(),
        content: payload,
    }
}

fn find_marker_span(text: &str) -> Option<(usize, usize)> {
    let start = text.find(AGENTS_SETUP_START)?;
    let tail = &text[start + AGENTS_SETUP_START.len()..];
    let rel_end = tail.find(AGENTS_SETUP_END)?;
    let end = start + AGENTS_SETUP_START.len() + rel_end + AGENTS_SETUP_END.len();
    Some((start, end))
}

fn render_agents_block(sv: bool) -> String {
    if sv {
        format!(
            "{AGENTS_SETUP_START}\n\
## Arkitektur & Token-snål navigation (NordArch)\n\
- Före ändring eller sökning i kodbasen: fråga `nordarch` i stället för att läsa många källfiler.\n\
  - Snabb startbrief för en kloss: `nordarch brief <kloss>`\n\
  - Snabb översikt: `nordarch overview`\n\
  - Hitta kloss, officiell byggkloss (`canonical_blocks`), symbol eller dokument: `nordarch find <ord>`\n\
  - Granska ansvar, filer, dokument & regler: `nordarch focus <kloss>`\n\
  - Hämta publika signaturer & radnummer: `nordarch api <kloss|fil>`\n\
  - Hitta vem som använder en symbol: `nordarch refs <symbol>`\n\
  - Räkna sprängradie före ändring: `nordarch impact <kloss>`\n\
  - Pröva om import är tillåten: `nordarch path <A> <B>`\n\
  - Förklara exakta filer och symboler bakom pilen A -> B: `nordarch why <A> <B>`\n\
  - Samlad städkoll (oanvända filer, publika delar, utgående klossar): `nordarch cleanup`\n\
  - Ändringshetta & dolda Git-kopplingar (skrivskyddat): `nordarch heat [--days 30|90]`\n\
  - Riskradar — prioritera var nästa insats gör störst nytta: `nordarch hotspots [--days 30|90]`\n\
  - Sök implicita tillstånd (globalt minne, klocka/slump/miljö, valfritt `--kind flags`): `nordarch state [--pure]`\n\
  - Leverans- & kontraktsvakt mot Git-baslinje: `nordarch review --base main [--strict]`\n\
  - Skrivvakt mot dubbelbygge (`canonical_blocks`): `nordarch guard --changed` (eller `--file <fil> --stdin` / `--hook-stdin`)\n\
  - Automatisk dubblettdetektering (Lager 1): `nordarch dupes [--file <fil>] [--base main] [--strict]`\n\
  - Visa flödesbudget eller kantfallsluckor: `nordarch flow [id]` / `nordarch matrix --gaps`\n\
  - Jämför mot Git-baslinje inför merge: `nordarch diff --base main --strict`\n\
- Läs alltid de faktiska filerna du ändrar före redigering — kontrakt och sammanfattningar ersätter inte källkod.\n\
- Före leverans/commit: `nordarch check --strict` måste ge exit 0 (`0 red`).\n\
{AGENTS_SETUP_END}"
        )
    } else {
        format!(
            "{AGENTS_SETUP_START}\n\
## Architecture & Low-Token Navigation (NordArch)\n\
- Before reading multiple source files or adding dependencies, query `nordarch` first:\n\
  - Compact block brief: `nordarch brief <block>`\n\
  - Compact map: `nordarch overview`\n\
  - Find block, canonical block (`canonical_blocks`), symbol or doc: `nordarch find <query>`\n\
  - Inspect files, docs and rules for a block: `nordarch focus <block>`\n\
  - Inspect public signatures & line numbers: `nordarch api <block|file>`\n\
  - Find cross-file references & callers for a symbol: `nordarch refs <symbol>`\n\
  - Check blast radius before API changes: `nordarch impact <block>`\n\
  - Verify whether A may import B: `nordarch path <A> <B>`\n\
  - Explain exact files and symbols behind edge A -> B: `nordarch why <A> <B>`\n\
  - Combined cleanup hints (unused files/symbols, deprecated blocks): `nordarch cleanup`\n\
  - Change heat & hidden Git couplings (read-only): `nordarch heat [--days 30|90]`\n\
  - Risk radar — prioritize where the next hour helps most: `nordarch hotspots [--days 30|90]`\n\
  - Search implicit state (global state, clock/random/env, optional `--kind flags`): `nordarch state [--pure]`\n\
  - Delivery & contract guard against Git baseline: `nordarch review --base main [--strict]`\n\
  - Canonical write guard (prevent reimplementing `canonical_blocks`): `nordarch guard --changed` (or `--file <file> --stdin` / `--hook-stdin`)\n\
  - Automatic duplicate detection (Layer 1): `nordarch dupes [--file <file>] [--base main] [--strict]`\n\
  - Inspect flow budgets or matrix gaps: `nordarch flow [id]` / `nordarch matrix --gaps`\n\
  - Compare changes against Git base before merge: `nordarch diff --base main --strict`\n\
- Always read the actual files you modify before editing — contracts and summaries do not replace source code.\n\
- Before finishing any change, run `nordarch check --strict` (must exit 0).\n\
{AGENTS_SETUP_END}"
        )
    }
}
