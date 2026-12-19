use super::{apply_token_budget, labels_for, to_pretty_json, FormatOptions, OutputLang};
use crate::analyzer::PatchResult;
use crate::schema::{ProposalPayload, ProposalSpec};

pub fn format_patch_result(res: &PatchResult, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(res);
    }
    let l = labels_for(opts.lang);
    let verb = match (res.action.as_str(), opts.lang) {
        ("block_add", OutputLang::Sv) => "KLOSS SKAPAD",
        ("block_add", OutputLang::En) => "BLOCK ADDED",
        ("block_update", OutputLang::Sv) => "KLOSS UPPDATERAD",
        ("block_update", OutputLang::En) => "BLOCK UPDATED",
        ("drift_approve", OutputLang::Sv) => "DRIFT GODKÄND",
        ("drift_approve", OutputLang::En) => "DRIFT APPROVED",
        ("drift_reject", OutputLang::Sv) => "DRIFT AVSLAGEN",
        ("drift_reject", OutputLang::En) => "DRIFT REJECTED",
        ("matrix_set", OutputLang::Sv) => "MATRIS UPPDATERAD",
        ("matrix_set", OutputLang::En) => "MATRIX UPDATED",
        ("proposal_reject", OutputLang::Sv) => "FÖRSLAG AVSLAGET",
        ("proposal_reject", OutputLang::En) => "PROPOSAL REJECTED",
        ("allow_duplicate", OutputLang::Sv) => "DUBBLETTUNDANTAG TILLAGT",
        ("allow_duplicate", OutputLang::En) => "DUPLICATE ALLOWED",
        ("learning_add", OutputLang::Sv) => "LÄRDOM TILLAGD",
        ("learning_add", OutputLang::En) => "LEARNING ADDED",
        ("exclude_add", OutputLang::Sv) => "UNDANTAG TILLAGT",
        ("exclude_add", OutputLang::En) => "EXCLUDE ADDED",
        ("exclude_remove", OutputLang::Sv) => "UNDANTAG BORTTAGET",
        ("exclude_remove", OutputLang::En) => "EXCLUDE REMOVED",
        _ => res.action.as_str(),
    };
    let status = if res.changed { l.ok } else { "NOOP" };
    let line = format!("{status} {verb}: {} ({})", res.target, res.detail);
    apply_token_budget(&[line], opts.max_tokens, l.use_json_hint, l.more_word)
}

pub fn format_proposal_written(
    proposal: &ProposalSpec,
    path_label: &str,
    opts: &FormatOptions,
) -> String {
    if opts.json {
        return to_pretty_json(proposal);
    }
    let l = labels_for(opts.lang);
    let kind_detail = match &proposal.payload {
        ProposalPayload::BlockAdd { block } => format!("block_add {}", block.id),
        ProposalPayload::DriftMap { path, block } => format!("drift_map {path} -> {block}"),
        ProposalPayload::MatrixSet {
            matrix,
            cell,
            owner,
            ..
        } => format!("matrix_set {matrix}[{cell}] owner={owner}"),
        ProposalPayload::AllowDuplicate { symbol } => format!("allow_duplicate {symbol}"),
        ProposalPayload::LearningAdd { block, rule, .. } => {
            format!("learning_add {block}: {rule}")
        }
    };
    let verb = match opts.lang {
        OutputLang::Sv => "FÖRSLAG SPARAT",
        OutputLang::En => "PROPOSAL SAVED",
    };
    let line = format!("{verb} {}: {kind_detail} -> {path_label}", proposal.id);
    apply_token_budget(&[line], opts.max_tokens, l.use_json_hint, l.more_word)
}
