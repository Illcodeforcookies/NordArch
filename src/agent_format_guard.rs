use super::{apply_token_budget, labels_for, to_pretty_json, FormatOptions, OutputLang};
use crate::analyzer::GuardReport;
use crate::schema::CanonicalSeverity;

pub fn format_guard(report: &GuardReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let l = labels_for(opts.lang);
    let sv = opts.lang == OutputLang::Sv;
    if report.violations.is_empty() {
        let files_word = if report.checked_files == 1 {
            if sv { "fil" } else { "file" }
        } else if sv {
            "filer"
        } else {
            "files"
        };
        let header = if sv {
            format!("OK GUARD ({} {files_word} · 0 nya brott)", report.checked_files)
        } else {
            format!("OK GUARD ({} {files_word} · 0 new violations)", report.checked_files)
        };
        return apply_token_budget(&[header], opts.max_tokens, l.use_json_hint, l.more_word);
    }

    let header = if report.blocked {
        if sv {
            format!(
                "BLOCK GUARD ({} blockerande · {} varningar)",
                report.blocking_count, report.warning_count
            )
        } else {
            format!(
                "BLOCK GUARD ({} blocking · {} warnings)",
                report.blocking_count, report.warning_count
            )
        }
    } else if sv {
        format!(
            "WARN GUARD (0 blockerande · {} varningar)",
            report.warning_count
        )
    } else {
        format!(
            "WARN GUARD (0 blocking · {} warnings)",
            report.warning_count
        )
    };

    let mut lines = vec![header];
    for v in &report.violations {
        let sev = match (v.blocking, v.severity) {
            (true, _) => "BLOCK",
            (false, CanonicalSeverity::Warn) => "WARN",
            (false, _) => "INFO",
        };
        let line_part = if v.new_lines.is_empty() {
            String::new()
        } else {
            format!(
                ", L{}",
                v.new_lines
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        let syms = if v.owner_symbols.is_empty() {
            String::new()
        } else {
            format!(" ({})", v.owner_symbols.join(", "))
        };
        let use_word = if sv { "Använd" } else { "Use" };
        lines.push(format!(
            "{sev} [{}] {} (+{}: {}->{}{line_part}) — {} | {use_word}: {}{syms}",
            v.canonical_id,
            v.path,
            v.added_count,
            v.old_count,
            v.new_count,
            v.message,
            v.owner_paths.join(", ")
        ));
    }

    apply_token_budget(&lines, opts.max_tokens, l.use_json_hint, l.more_word)
}
