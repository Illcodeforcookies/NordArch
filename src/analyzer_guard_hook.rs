use super::analyzer_guard::GuardReport;
use crate::schema::Lang;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookProtocol {
    Auto,
    Antigravity,
    Claude,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookEditOp {
    Write {
        content: String,
        append: bool,
    },
    Replace {
        target: String,
        replacement: String,
        replace_all: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHookRequest {
    pub protocol: HookProtocol,
    pub raw_path: String,
    pub ops: Vec<HookEditOp>,
}

pub fn parse_hook_stdin_json(
    raw_json: &str,
    requested: HookProtocol,
) -> Result<Option<ParsedHookRequest>, String> {
    let trimmed = raw_json.trim_start_matches('\u{FEFF}').trim();
    if trimmed.is_empty() {
        return Err("Tom hook-payload på stdin.".to_string());
    }
    let value: Value =
        serde_json::from_str(trimmed).map_err(|e| format!("Ogiltig hook-JSON på stdin: {e}"))?;
    let Some(obj) = value.as_object() else {
        return Err("Hook-payload måste vara ett JSON-objekt.".to_string());
    };

    if let Some(tool_args) = obj
        .get("toolCall")
        .and_then(|tc| tc.get("args"))
        .and_then(Value::as_object)
    {
        let protocol = match requested {
            HookProtocol::Auto => HookProtocol::Antigravity,
            other => other,
        };
        return Ok(parse_antigravity_args(tool_args, protocol));
    }

    if let Some(tool_input) = obj.get("tool_input").and_then(Value::as_object) {
        let protocol = match requested {
            HookProtocol::Auto => HookProtocol::Claude,
            other => other,
        };
        return Ok(parse_claude_input(tool_input, protocol));
    }

    Ok(None)
}

fn parse_antigravity_args(
    args: &serde_json::Map<String, Value>,
    protocol: HookProtocol,
) -> Option<ParsedHookRequest> {
    let raw_path = args
        .get("Path")
        .or_else(|| args.get("path"))
        .or_else(|| args.get("file_path"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    if raw_path.is_empty() {
        return None;
    }

    let mut ops = Vec::new();
    if let Some(content) = args.get("Content").and_then(Value::as_str) {
        let append = args.get("Append").and_then(Value::as_bool).unwrap_or(false);
        ops.push(HookEditOp::Write {
            content: content.to_string(),
            append,
        });
    }
    if let Some(edits) = args.get("Edits").and_then(Value::as_array) {
        for ed in edits {
            if let Some(ed_obj) = ed.as_object() {
                if let Some(rep) = ed_obj.get("Replacement").and_then(Value::as_str) {
                    let target = ed_obj
                        .get("Target")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    ops.push(HookEditOp::Replace {
                        target,
                        replacement: rep.to_string(),
                        replace_all: true,
                    });
                }
            }
        }
    }
    if ops.is_empty() {
        if let Some(rep) = args.get("Replacement").and_then(Value::as_str) {
            let target = args
                .get("Target")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            ops.push(HookEditOp::Replace {
                target,
                replacement: rep.to_string(),
                replace_all: true,
            });
        }
    }

    if ops.is_empty() {
        return None;
    }
    Some(ParsedHookRequest {
        protocol,
        raw_path,
        ops,
    })
}

fn parse_claude_input(
    input: &serde_json::Map<String, Value>,
    protocol: HookProtocol,
) -> Option<ParsedHookRequest> {
    let raw_path = input
        .get("file_path")
        .or_else(|| input.get("path"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    if raw_path.is_empty() {
        return None;
    }

    let mut ops = Vec::new();
    if let Some(content) = input.get("content").and_then(Value::as_str) {
        ops.push(HookEditOp::Write {
            content: content.to_string(),
            append: false,
        });
    }
    if let Some(edits) = input.get("edits").and_then(Value::as_array) {
        for ed in edits {
            if let Some(ed_obj) = ed.as_object() {
                if let Some(new_str) = ed_obj.get("new_string").and_then(Value::as_str) {
                    let old_str = ed_obj
                        .get("old_string")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let replace_all = ed_obj
                        .get("replace_all")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    ops.push(HookEditOp::Replace {
                        target: old_str,
                        replacement: new_str.to_string(),
                        replace_all,
                    });
                }
            }
        }
    }
    if ops.is_empty() {
        if let Some(new_str) = input.get("new_string").and_then(Value::as_str) {
            let old_str = input
                .get("old_string")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let replace_all = input
                .get("replace_all")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            ops.push(HookEditOp::Replace {
                target: old_str,
                replacement: new_str.to_string(),
                replace_all,
            });
        }
    }

    if ops.is_empty() {
        return None;
    }
    Some(ParsedHookRequest {
        protocol,
        raw_path,
        ops,
    })
}

pub fn reconstruct_edited_source(existing: &str, ops: &[HookEditOp]) -> String {
    let existing_norm = normalize_lf(existing);
    let norm_ops: Vec<HookEditOp> = ops
        .iter()
        .map(|op| match op {
            HookEditOp::Write { content, append } => HookEditOp::Write {
                content: normalize_lf(content),
                append: *append,
            },
            HookEditOp::Replace {
                target,
                replacement,
                replace_all,
            } => HookEditOp::Replace {
                target: normalize_lf(target),
                replacement: normalize_lf(replacement),
                replace_all: *replace_all,
            },
        })
        .collect();

    if let Some(HookEditOp::Write { content, append }) = norm_ops.first() {
        if norm_ops.len() == 1 {
            if *append {
                let mut out = String::with_capacity(existing_norm.len() + content.len());
                out.push_str(&existing_norm);
                out.push_str(content);
                return out;
            }
            return content.clone();
        }
    }

    let mut current = existing_norm.clone();
    let mut replace_spans: Vec<(usize, usize, &str)> = Vec::new();
    let mut all_are_nonoverlapping_replaces = true;

    for op in &norm_ops {
        match op {
            HookEditOp::Write { content, append } => {
                all_are_nonoverlapping_replaces = false;
                if *append {
                    current.push_str(content);
                } else {
                    current = content.clone();
                }
            }
            HookEditOp::Replace {
                target,
                replacement,
                replace_all,
            } => {
                if !target.is_empty() && all_are_nonoverlapping_replaces {
                    if *replace_all {
                        let mut start = 0usize;
                        let mut found = false;
                        while let Some(rel) = existing_norm[start..].find(target.as_str()) {
                            found = true;
                            let abs = start + rel;
                            replace_spans.push((abs, abs + target.len(), replacement.as_str()));
                            start = abs + target.len();
                        }
                        if !found {
                            all_are_nonoverlapping_replaces = false;
                        }
                    } else if let Some(abs) = existing_norm.find(target.as_str()) {
                        replace_spans.push((abs, abs + target.len(), replacement.as_str()));
                    } else {
                        all_are_nonoverlapping_replaces = false;
                    }
                } else {
                    all_are_nonoverlapping_replaces = false;
                }
            }
        }
    }

    if all_are_nonoverlapping_replaces && !replace_spans.is_empty() {
        replace_spans.sort_by_key(|(s, e, _)| (*s, *e));
        let overlaps = replace_spans.windows(2).any(|w| w[0].1 > w[1].0);
        if !overlaps {
            let mut out = String::with_capacity(existing_norm.len() + 64);
            let mut cursor = 0usize;
            for (s, e, rep) in replace_spans {
                out.push_str(&existing_norm[cursor..s]);
                out.push_str(rep);
                cursor = e;
            }
            out.push_str(&existing_norm[cursor..]);
            return out;
        }
    }

    let mut fallback = existing_norm;
    for op in &norm_ops {
        match op {
            HookEditOp::Write { content, append } => {
                if *append {
                    fallback.push_str(content);
                } else {
                    fallback = content.clone();
                }
            }
            HookEditOp::Replace {
                target,
                replacement,
                replace_all,
            } => {
                if target.is_empty() {
                    if !fallback.is_empty() {
                        fallback.push('\n');
                    }
                    fallback.push_str(replacement);
                } else if fallback.contains(target.as_str()) {
                    fallback = if *replace_all {
                        fallback.replace(target.as_str(), replacement.as_str())
                    } else {
                        fallback.replacen(target.as_str(), replacement.as_str(), 1)
                    };
                }
                // Vid miss på icke-tom target: lämna fallback oförändrad i stället för att
                // appendera replacement och dubbelräkna gammal skuld.
            }
        }
    }
    fallback
}

fn normalize_lf(raw: &str) -> String {
    if raw.contains('\r') {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw.to_string()
    }
}

pub fn format_antigravity_hook_response(report: &GuardReport, lang: Lang) -> String {
    if !report.blocked {
        return r#"{"decision":"allow"}"#.to_string();
    }
    let sv = lang == Lang::Sv;
    let mut parts = Vec::new();
    for v in report.violations.iter().filter(|v| v.blocking) {
        let owners = v.owner_paths.join(", ");
        let syms = if v.owner_symbols.is_empty() {
            String::new()
        } else {
            format!(" ({})", v.owner_symbols.join(", "))
        };
        let lines = if v.new_lines.is_empty() {
            String::new()
        } else {
            format!(
                " L{}",
                v.new_lines
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        if sv {
            parts.push(format!(
                "[{}] {} (+{}{lines}): {} — använd {owners}{syms}",
                v.canonical_id, v.path, v.added_count, v.message
            ));
        } else {
            parts.push(format!(
                "[{}] {} (+{}{lines}): {} — use {owners}{syms}",
                v.canonical_id, v.path, v.added_count, v.message
            ));
        }
    }
    let reason = if sv {
        format!("NordArch guard blockerade ändringen: {}", parts.join(" | "))
    } else {
        format!("NordArch guard blocked edit: {}", parts.join(" | "))
    };
    serde_json::json!({ "decision": "deny", "reason": reason }).to_string()
}
