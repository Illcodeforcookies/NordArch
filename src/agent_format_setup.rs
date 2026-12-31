use super::{apply_token_budget, labels_for, to_pretty_json, FormatOptions, OutputLang};
use crate::analyzer::{SetupPlan, SetupStepStatus};
use serde::Serialize;

#[derive(Serialize)]
struct SetupJsonOutput<'a> {
    written: bool,
    #[serde(flatten)]
    plan: &'a SetupPlan,
}

pub fn format_setup(plan: &SetupPlan, written: bool, opts: &FormatOptions) -> String {
    if opts.json {
        let payload = SetupJsonOutput { written, plan };
        return to_pretty_json(&payload);
    }

    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    let mode_label = match (written, sv) {
        (true, true) => "skriven",
        (false, true) => "förhandsgranskning",
        (true, false) => "written",
        (false, false) => "dry-run",
    };

    let zones_word = if sv { "zoner" } else { "zones" };
    let docs_word = if sv { "dokument" } else { "docs" };
    let mut lines = vec![format!(
        "SETUP {} ({mode_label}) · {} {zones_word} · {} {} · {} {docs_word}",
        plan.project,
        plan.arch_spec.zones.len(),
        plan.arch_spec.blocks.len(),
        l.blocks_word,
        plan.arch_spec.docs.len(),
    )];

    let mut any_change = false;
    for action in &plan.actions {
        if action.status != SetupStepStatus::Keep {
            any_change = true;
        }
        let tag = status_tag(action.status, written, sv);
        lines.push(format!("  [{tag}] {} — {}", action.path, action.description));
    }

    if !written && any_change {
        lines.push(if sv {
            "TIPS: Lägg till --write för att applicera (eller --force för att skriva över befintliga filer)."
                .to_string()
        } else {
            "HINT: Pass --write to apply (or --force to overwrite existing files).".to_string()
        });
    } else if !any_change {
        lines.push(if sv {
            "OK: Allt är redan uppsatt (0 ändringar behövs).".to_string()
        } else {
            "OK: Already configured (0 changes needed).".to_string()
        });
    }
    if plan.actions.iter().any(|a| a.path == ".githooks/pre-commit") {
        lines.push(if sv {
            "GIT: Aktivera pre-commit med `git config core.hooksPath .githooks`.".to_string()
        } else {
            "GIT: Enable pre-commit with `git config core.hooksPath .githooks`.".to_string()
        });
    }

    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}

fn status_tag(status: SetupStepStatus, written: bool, sv: bool) -> &'static str {
    match (status, written, sv) {
        (SetupStepStatus::Create, false, true) => "SKAPA",
        (SetupStepStatus::Update, false, true) => "UPPDATERA",
        (SetupStepStatus::Keep, false, true) => "BEHÅLL",
        (SetupStepStatus::Overwrite, false, true) => "SKRIV ÖVER",
        (SetupStepStatus::Create, true, true) => "SKAPAD",
        (SetupStepStatus::Update, true, true) => "UPPDATERAD",
        (SetupStepStatus::Keep, true, true) => "BEHÅLLEN",
        (SetupStepStatus::Overwrite, true, true) => "ÖVERSKRIVEN",
        (SetupStepStatus::Create, false, false) => "CREATE",
        (SetupStepStatus::Update, false, false) => "UPDATE",
        (SetupStepStatus::Keep, false, false) => "KEEP",
        (SetupStepStatus::Overwrite, false, false) => "OVERWRITE",
        (SetupStepStatus::Create, true, false) => "CREATED",
        (SetupStepStatus::Update, true, false) => "UPDATED",
        (SetupStepStatus::Keep, true, false) => "KEPT",
        (SetupStepStatus::Overwrite, true, false) => "OVERWRITTEN",
    }
}
