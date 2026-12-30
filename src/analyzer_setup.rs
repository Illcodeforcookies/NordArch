use super::analyzer_init::generate_initial_arch;
use super::analyzer_types::InitDiscovery;
use crate::schema::{strip_utf8_bom, ArchSpec};
use serde::{Deserialize, Serialize};

const AGENTS_SETUP_START: &str = "<!-- nordarch:setup:start -->";
const AGENTS_SETUP_END: &str = "<!-- nordarch:setup:end -->";
const ARCH_JSON_REL_PATH: &str = "docs/arch.json";
const AGENTS_MD_REL_PATH: &str = "AGENTS.md";
const HOOK_REL_PATH: &str = ".agents/hooks/nordarch-check.ps1";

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
    let arch_spec = generate_initial_arch(discovery, sv);
    let project = arch_spec.meta.project.clone();

    let arch_action = plan_arch_action(existing.arch_exists, sv, force);
    let agents_action = plan_agents_action(&project, existing.agents_md.as_deref(), sv, force);
    let hook_action = plan_hook_action(existing.hook_exists, sv, force);

    SetupPlan {
        project,
        arch_spec,
        actions: vec![arch_action, agents_action, hook_action],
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
        "& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw \"Arkitekturkontroll misslyckades!\" }\n& nordarch dupes --lang sv\n"
    } else {
        "& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw \"Architecture check failed!\" }\n& nordarch dupes --lang en\n"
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
  - Hitta kloss, symbol eller dokument: `nordarch find <ord>`\n\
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
  - Find block, symbol or doc: `nordarch find <query>`\n\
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
  - Automatic duplicate detection (Layer 1): `nordarch dupes [--file <file>] [--base main] [--strict]`\n\
  - Inspect flow budgets or matrix gaps: `nordarch flow [id]` / `nordarch matrix --gaps`\n\
  - Compare changes against Git base before merge: `nordarch diff --base main --strict`\n\
- Always read the actual files you modify before editing — contracts and summaries do not replace source code.\n\
- Before finishing any change, run `nordarch check --strict` (must exit 0).\n\
{AGENTS_SETUP_END}"
        )
    }
}
