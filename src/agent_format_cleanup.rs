use super::{apply_section_token_budget, to_pretty_json, FormatOptions, OutputLang};
use crate::analyzer::CleanupReport;

pub fn format_cleanup(report: &CleanupReport, opts: &FormatOptions) -> String {
    if opts.json {
        return to_pretty_json(report);
    }

    let sv = opts.lang == OutputLang::Sv;
    let total = report.unused_file_count + report.unused_symbol_count + report.deprecated_block_count;
    let mut scope_parts = Vec::new();
    if let Some(zf) = &report.zone_filter {
        scope_parts.push(if sv {
            format!("zon={zf}")
        } else {
            format!("zone={zf}")
        });
    }
    if let Some(bf) = &report.block_filter {
        scope_parts.push(if sv {
            format!("kloss={bf}")
        } else {
            format!("block={bf}")
        });
    }
    let scope = if scope_parts.is_empty() {
        String::new()
    } else {
        format!(" [{}]", scope_parts.join(" "))
    };

    let header = if sv {
        format!(
            "STÄDKOLL {}{scope} | filer={} symboler={} utgående={} undantag={}",
            report.project,
            report.unused_file_count,
            report.unused_symbol_count,
            report.deprecated_block_count,
            report.suppressed_count
        )
    } else {
        format!(
            "CLEANUP {}{scope} | unused_files={} unused_symbols={} deprecated={} suppressed={}",
            report.project,
            report.unused_file_count,
            report.unused_symbol_count,
            report.deprecated_block_count,
            report.suppressed_count
        )
    };

    let mut lines = vec![header];
    if total == 0 {
        lines.push(if sv {
            "OK — inga troligen oanvända filer, publika delar eller utgående klossar hittades.".to_string()
        } else {
            "OK — no possibly unused files, public symbols, or deprecated blocks found.".to_string()
        });
        return apply_section_token_budget(&lines, opts.max_tokens, "nordarch cleanup --json", sv);
    }

    if !report.unused_files.is_empty() {
        lines.push(if sv {
            format!("OANVÄNDA FILER ({}):", report.unused_file_count)
        } else {
            format!("UNUSED FILES ({}):", report.unused_file_count)
        });
        for f in &report.unused_files {
            let blk = f.block_id.as_deref().unwrap_or("-");
            let unit = if sv { "rader" } else { "lines" };
            lines.push(format!("- {} [{blk}] ({} {unit})", f.path, f.lines));
        }
    }

    if !report.unused_symbols.is_empty() {
        lines.push(if sv {
            format!("OANVÄNDA SYMBOLER ({}):", report.unused_symbol_count)
        } else {
            format!("UNUSED SYMBOLS ({}):", report.unused_symbol_count)
        });
        for s in &report.unused_symbols {
            let blk = s.block_id.as_deref().unwrap_or("-");
            lines.push(format!("- {}:{} [{blk}] {} {}", s.path, s.line, s.kind, s.name));
        }
    }

    if !report.deprecated_blocks.is_empty() {
        lines.push(if sv {
            format!("UTGÅENDE KLOSSAR ({}):", report.deprecated_block_count)
        } else {
            format!("DEPRECATED BLOCKS ({}):", report.deprecated_block_count)
        });
        for b in &report.deprecated_blocks {
            let tag = if b.ready_to_delete {
                if sv { " [redo att radera]" } else { " [ready to delete]" }
            } else {
                ""
            };
            let caller_lbl = if sv { "anropare" } else { "callers" };
            lines.push(format!(
                "- {} [{}] {caller_lbl}={}{tag}",
                b.id, b.zone, b.caller_count
            ));
        }
    }

    apply_section_token_budget(&lines, opts.max_tokens, "nordarch cleanup --json", sv)
}
