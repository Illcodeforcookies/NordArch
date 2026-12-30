use super::agent_format_i18n::{localize_finding_message, OutputLang};
use super::{
    apply_section_token_budget, join_capped, severity_label, short_file_name, to_pretty_json,
    FormatOptions,
};
use crate::analyzer::{
    ContractChangeImpact, ContractChangeKind, ReviewReport, ReviewVerdict,
};

pub fn format_review(report: &ReviewReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let sv = opts.lang == OutputLang::Sv;
    let verdict_label = match (report.verdict, sv) {
        (ReviewVerdict::Ok, _) => "OK",
        (ReviewVerdict::Warn, true) => "VARNING",
        (ReviewVerdict::Warn, false) => "WARN",
        (ReviewVerdict::Block, true) => "STOPP",
        (ReviewVerdict::Block, false) => "BLOCK",
    };

    let header = if sv {
        format!(
            "GRANSKNING vs {}: {verdict_label} | brytande={} ändrade={} nya={} · +R={} +Y={} +pilbrott={} · otestade={}",
            report.base_ref,
            report.breaking_contract_count,
            report.changed_contract_count,
            report.added_contract_count,
            report.new_red_count,
            report.new_yellow_count,
            report.new_violating_edge_count,
            report.untested_touched_blocks.len()
        )
    } else {
        format!(
            "REVIEW vs {}: {verdict_label} | breaking={} changed={} added={} · +R={} +Y={} +viol_edge={} · untested={}",
            report.base_ref,
            report.breaking_contract_count,
            report.changed_contract_count,
            report.added_contract_count,
            report.new_red_count,
            report.new_yellow_count,
            report.new_violating_edge_count,
            report.untested_touched_blocks.len()
        )
    };

    let mut lines = vec![header];

    if !report.contract_changes.is_empty() {
        lines.push(if sv {
            format!("KONTRAKTSÄNDRINGAR ({}):", report.contract_changes.len())
        } else {
            format!("CONTRACT CHANGES ({}):", report.contract_changes.len())
        });
        for c in &report.contract_changes {
            let impact = match (c.impact, sv) {
                (ContractChangeImpact::Breaking, true) => "BRYTANDE",
                (ContractChangeImpact::Breaking, false) => "BREAKING",
                (ContractChangeImpact::Changed, true) => "ÄNDRAD",
                (ContractChangeImpact::Changed, false) => "CHANGED",
                (ContractChangeImpact::Added, true) => "NY",
                (ContractChangeImpact::Added, false) => "ADDED",
            };
            let change = match (c.change, sv) {
                (ContractChangeKind::Removed, true) => "borttagen",
                (ContractChangeKind::Removed, false) => "removed",
                (ContractChangeKind::SignatureChanged, true) => "signatur ändrad",
                (ContractChangeKind::SignatureChanged, false) => "signature_changed",
                (ContractChangeKind::MemberRemoved, true) => "medlem borttagen",
                (ContractChangeKind::MemberRemoved, false) => "member_removed",
                (ContractChangeKind::MemberChanged, true) => "medlem ändrad",
                (ContractChangeKind::MemberChanged, false) => "member_changed",
                (ContractChangeKind::MemberAdded, true) => "medlem tillagd",
                (ContractChangeKind::MemberAdded, false) => "member_added",
                (ContractChangeKind::Added, true) => "tillagd",
                (ContractChangeKind::Added, false) => "added",
            };
            let sym = match &c.member {
                Some(m) => format!("{}.{m}", c.symbol),
                None => c.symbol.clone(),
            };
            let callers = if c.callers.is_empty() {
                String::new()
            } else {
                format!(
                    " {}={}",
                    if sv { "anropare" } else { "callers" },
                    join_capped(&c.callers, 4, ",")
                )
            };
            lines.push(format!(
                "- [{impact}] {} {} ({change}) {}{callers}",
                c.block_id,
                sym,
                short_file_name(&c.path)
            ));
        }
    }

    for f in &report.diff.findings_added {
        let sev = severity_label(f.severity);
        let target = f.path.as_deref().or(f.block_id.as_deref()).unwrap_or("-");
        let msg = localize_finding_message(&f.rule, &f.message, opts.lang);
        lines.push(format!("+{} {sev} [{}] {target}: {msg}", if sv { "FYND" } else { "FINDING" }, f.rule));
    }

    for e in &report.diff.edges_added {
        let viol = if e.has_violation { " [!]" } else { "" };
        lines.push(format!("+{} {} -> {}{viol}", if sv { "PIL" } else { "EDGE" }, e.from, e.to));
    }

    if !report.affected_tests.is_empty() {
        lines.push(if sv {
            format!("BERÖRDA TESTER ({}):", report.affected_tests.len())
        } else {
            format!("AFFECTED TESTS ({}):", report.affected_tests.len())
        });
        for item in &report.affected_tests {
            let paths: Vec<String> = item
                .tests
                .iter()
                .map(|t| short_file_name(&t.path).to_string())
                .collect();
            lines.push(format!(
                "- {}: {}",
                item.block_id,
                join_capped(&paths, 4, ", ")
            ));
        }
    }

    if !report.untested_touched_blocks.is_empty() {
        lines.push(format!(
            "{}: {}",
            if sv { "OTESTADE KLOSSAR" } else { "UNTESTED BLOCKS" },
            join_capped(&report.untested_touched_blocks, 8, ", ")
        ));
    }

    if !report.duplicate_warnings.is_empty() {
        lines.push(if sv {
            format!("MÖJLIGA DUBBLETTER ({}):", report.duplicate_warnings.len())
        } else {
            format!("POSSIBLE DUPLICATES ({}):", report.duplicate_warnings.len())
        });
        for d in &report.duplicate_warnings {
            let ex_blk = d.existing.block_id.as_deref().unwrap_or("-");
            lines.push(format!(
                "- [{}%] {}:{} {} ≈ {}:{} {} ({ex_blk})",
                d.similarity_pct,
                short_file_name(&d.source.path),
                d.source.line,
                d.source.name,
                short_file_name(&d.existing.path),
                d.existing.line,
                d.existing.name,
            ));
        }
    }

    let hint = "nordarch review --json";
    apply_section_token_budget(&lines, opts.max_tokens, hint, sv)
}
