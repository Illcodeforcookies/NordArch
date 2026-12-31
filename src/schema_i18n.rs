include!(concat!(env!("OUT_DIR"), "/locales_generated.rs"));

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Sv,
}

impl Lang {
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "sv" => Some(Self::Sv),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Sv => "sv",
        }
    }
}

fn table_for(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::En => EN_LOCALE,
        Lang::Sv => SV_LOCALE,
    }
}

fn lookup_raw(lang: Lang, key: &str) -> Option<&'static str> {
    let table = table_for(lang);
    table
        .binary_search_by_key(&key, |(k, _)| k)
        .ok()
        .map(|idx| table[idx].1)
}

pub fn tr(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let template = lookup_raw(lang, key)
        .or_else(|| lookup_raw(Lang::En, key))
        .unwrap_or(key);
    let mut out = template.to_string();
    for (name, val) in args {
        let needle = format!("{{{name}}}");
        out = out.replace(&needle, val);
    }
    out
}

pub fn locale_json(lang: Lang) -> &'static str {
    match lang {
        Lang::En => EN_LOCALE_JSON,
        Lang::Sv => SV_LOCALE_JSON,
    }
}

pub fn locale_keys() -> Vec<&'static str> {
    EN_LOCALE.iter().map(|(k, _)| *k).collect()
}

pub fn localize_finding_msg(lang: Lang, rule: &str, msg: &str) -> String {
    if lang == Lang::Sv {
        return msg.to_string();
    }
    match rule {
        "cycle" => msg.replacen("Cirkelberoende:", "Cycle:", 1),
        "zone_dep" => msg.replace(" ej tillåten (", " not allowed ("),
        "forbid_tag_dep" => msg.replacen(" förbjuden: ", " forbidden: ", 1),
        "facade_bypass" => msg
            .replace(" kringgår fasaden i ", " bypasses facade of ")
            .replace("Importera fasaden ", "Import facade ")
            .replace(" i stället för ", " instead of "),
        "file_lines_limit" => msg.replace(" rader (över taket)", " lines (over limit)"),
        "file_lines_warn" => msg.replace(" rader (närmar sig taket)", " lines (approaching limit)"),
        "unmapped_file" => match msg {
            "Fil saknar byggkloss i arch.json" => tr(lang, "finding.unmapped_file", &[]),
            "Okänd fil utanför byggklossarna (drift-inkorg)" => {
                tr(lang, "finding.unmapped_drift", &[])
            }
            _ => msg.to_string(),
        },
        "missing_symbol" => msg
            .replacen("Officiell symbol ", "Declared symbol ", 1)
            .replace(" saknas i klossen ", " missing in block "),
        "missing_doc" => msg
            .replacen("Dokument ", "Document ", 1)
            .replace(" saknas på disk: ", " missing on disk: "),
        "rejected_drift" => msg
            .replacen("Avslagen drift-fil finns kvar på disk: ", "Rejected drift file still on disk: ", 1)
            .replace("(ta bort filen eller godkänn till en kloss)", "(delete file or approve to a block)"),
        "parse_error" => msg.replacen("Kunde inte parsa AST:", "Failed to parse AST:", 1),
        "possible_duplicate" => msg
            .replacen("Möjlig dubblettsymbol ", "Possible duplicate symbol ", 1)
            .replace(" i flera klossar: ", " across blocks: "),
        "orphan_doc" => msg.replacen(
            "Föräldralöst dokument utanför docs[] i arch.json: ",
            "Orphan document outside docs[] in arch.json: ",
            1,
        ),
        "stale_doc_ref" => msg
            .replacen("Dokument '", "Document '", 1)
            .replace("' refererar till saknad fil: ", "' references missing file: "),
        "unsafe_sql" => msg
            .replacen("Interpolerad sträng ($\"...\") i SQL-fråga på rad ", "Interpolated string ($\"...\") in SQL query on line ", 1)
            .replacen("Dynamisk strängsammanslagning (+) i SQL-fråga på rad ", "Dynamic string concatenation (+) in SQL query on line ", 1)
            .replacen("string.Format(...) i SQL-fråga på rad ", "string.Format(...) in SQL query on line ", 1)
            .replace(": använd parametriserad SQL (@param / $1) i stället.", ": use parameterized SQL (@param / $1) instead."),
        "sql_boundary" => msg
            .replacen("Databas/SQL-kod (", "Database/SQL code (", 1)
            .replace(") utanför tillåtet lagringslager (", ") outside allowed storage layer (")
            .replace("tillåtna taggar: ", "allowed tags: ")
            .replace("ej tillåten i 'pure'/'ui'-kloss", "not allowed in 'pure'/'ui' block"),
        "pure_global_state" => msg
            .replacen("Dolt globalt/delat tillstånd ", "Hidden global/shared state ", 1)
            .replace(" på rad ", " on line ")
            .replace(" i ren kloss ('pure'): ", " in pure block ('pure'): "),
        "pure_env_state" => msg
            .replacen("Dold klocka/slump/miljö ", "Hidden clock/random/env ", 1)
            .replace(" på rad ", " on line ")
            .replace(" i ren kloss ('pure'): ", " in pure block ('pure'): "),
        "canonical_violation" => msg
            .replacen("Officiell byggkloss '", "Canonical block '", 1)
            .replace("': träff (", "': hit (")
            .replace(" träff) på rad ", " hit) on line ")
            .replace(" träffar) på rad ", " hits) on line ")
            .replace(" — använd ", " — use "),
        "canonical_owner_missing" => msg
            .replacen("Officiell byggkloss '", "Canonical block '", 1)
            .replace("': ägarfil saknas för mönster '", "': owner file missing for pattern '"),
        "canonical_symbol_missing" => msg
            .replacen("Officiell byggkloss '", "Canonical block '", 1)
            .replace("': ägarsymbol '", "': owner symbol '")
            .replace("' saknas i ägarfilerna.", "' missing in owner files."),
        _ => msg.to_string(),
    }
}

pub fn localize_path_reason(lang: Lang, rule: &str, detail: &str) -> String {
    if lang == Lang::Sv {
        return detail.to_string();
    }
    match rule {
        "zone_dep" => detail.replace(" ej tillåten", " not allowed"),
        "facade_bypass" => detail
            .replace("Importera fasaden ", "Import facade ")
            .replace(" i stället för ", " instead of "),
        "cycle" => detail
            .replacen("Sluter cirkel:", "Closes cycle:", 1)
            .replacen("Sluter filcirkel:", "Closes file cycle:", 1),
        _ => detail.to_string(),
    }
}
