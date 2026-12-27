use crate::schema::ArchSpec;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputLang {
    #[default]
    En,
    Sv,
}

impl OutputLang {
    pub fn from_flag(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "en" => Ok(Self::En),
            "sv" => Ok(Self::Sv),
            other => Err(format!("Ogiltigt språk för --lang: '{other}' (använd sv eller en).")),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Sv => "sv",
        }
    }
}

pub(super) struct Labels {
    pub ok: &'static str,
    pub fail: &'static str,
    pub files_word: &'static str,
    pub blocks_word: &'static str,
    pub red_word: &'static str,
    pub yellow_word: &'static str,
    pub overview: &'static str,
    pub zones: &'static str,
    pub drift: &'static str,
    pub unmapped: &'static str,
    pub match_word: &'static str,
    pub no_match: &'static str,
    pub doc_tag: &'static str,
    pub focus: &'static str,
    pub summary: &'static str,
    pub callers: &'static str,
    pub deps: &'static str,
    pub files_upper: &'static str,
    pub symbols: &'static str,
    pub flows: &'static str,
    pub matrix: &'static str,
    pub docs_upper: &'static str,
    pub finding: &'static str,
    pub findings: &'static str,
    pub impact: &'static str,
    pub depth: &'static str,
    pub direct: &'static str,
    pub indirect: &'static str,
    pub allow: &'static str,
    pub deny: &'static str,
    pub exists_tag: &'static str,
    pub allowed_via: &'static str,
    pub planned: &'static str,
    pub all_word: &'static str,
    pub unmapped_tag: &'static str,
    pub block_eq: &'static str,
    pub more_word: &'static str,
    pub use_json_hint: &'static str,
    pub narrow_zone_hint: &'static str,
    pub narrow_depth_hint: &'static str,
    pub broad_query_hint: &'static str,
}

const EN_LABELS: Labels = Labels {
    ok: "OK",
    fail: "FAIL",
    files_word: "files",
    blocks_word: "blocks",
    red_word: "red",
    yellow_word: "yellow",
    overview: "OVERVIEW",
    zones: "ZONES",
    drift: "DRIFT",
    unmapped: "unmapped",
    match_word: "MATCH",
    no_match: "NO MATCH",
    doc_tag: "DOC",
    focus: "FOCUS",
    summary: "SUMMARY",
    callers: "CALLERS",
    deps: "DEPS",
    files_upper: "FILES",
    symbols: "SYMBOLS",
    flows: "FLOWS",
    matrix: "MATRIX",
    docs_upper: "DOCS",
    finding: "FINDING",
    findings: "FINDINGS",
    impact: "IMPACT",
    depth: "depth",
    direct: "direct",
    indirect: "indirect",
    allow: "ALLOW",
    deny: "DENY",
    exists_tag: " (exists)",
    allowed_via: "Allowed via",
    planned: "planned",
    all_word: "all",
    unmapped_tag: "unmapped",
    block_eq: "block=",
    more_word: "more",
    use_json_hint: "use --json",
    narrow_zone_hint: "narrow with --zone <id>",
    narrow_depth_hint: "narrow with --depth 1",
    broad_query_hint: "try broader query",
};

const SV_LABELS: Labels = Labels {
    ok: "OK",
    fail: "FEL",
    files_word: "filer",
    blocks_word: "klossar",
    red_word: "röda",
    yellow_word: "gula",
    overview: "ÖVERSIKT",
    zones: "ZONER",
    drift: "DRIFT",
    unmapped: "okopplade",
    match_word: "TRÄFF",
    no_match: "INGEN TRÄFF",
    doc_tag: "DOK",
    focus: "FOKUS",
    summary: "ROLL",
    callers: "ANROPARE",
    deps: "BEROENDEN",
    files_upper: "FILER",
    symbols: "SYMBOLER",
    flows: "FLÖDEN",
    matrix: "MATRIS",
    docs_upper: "DOKUMENT",
    finding: "FYND",
    findings: "FYND",
    impact: "PÅVERKAN",
    depth: "djup",
    direct: "direkt",
    indirect: "indirekt",
    allow: "TILLÅT",
    deny: "NEKA",
    exists_tag: " (finns redan)",
    allowed_via: "Tillåten via",
    planned: "planerad",
    all_word: "alla",
    unmapped_tag: "okopplad",
    block_eq: "kloss=",
    more_word: "fler",
    use_json_hint: "använd --json",
    narrow_zone_hint: "avgränsa med --zone <id>",
    narrow_depth_hint: "avgränsa med --depth 1",
    broad_query_hint: "prova bredare sökord",
};

pub(super) fn labels_for(lang: OutputLang) -> &'static Labels {
    match lang {
        OutputLang::En => &EN_LABELS,
        OutputLang::Sv => &SV_LABELS,
    }
}

pub(super) fn format_init_lines(
    spec: &ArchSpec,
    target_path: &str,
    written: bool,
    lang: OutputLang,
) -> (Vec<String>, &'static str) {
    let l = labels_for(lang);
    let mode_label = match (written, lang) {
        (true, OutputLang::Sv) => "skriven",
        (false, OutputLang::Sv) => "förhandsgranskning",
        (true, OutputLang::En) => "written",
        (false, OutputLang::En) => "dry-run",
    };
    let header = format!(
        "INIT {} ({mode_label} -> {target_path}) · {} {} · {} {} · {} {}",
        spec.meta.project,
        spec.zones.len(),
        if lang == OutputLang::Sv { "zoner" } else { "zones" },
        spec.blocks.len(),
        l.blocks_word,
        spec.docs.len(),
        if lang == OutputLang::Sv { "dokument" } else { "docs" }
    );
    let zone_summary: Vec<String> = spec
        .zones
        .iter()
        .map(|z| {
            let count = spec.blocks.iter().filter(|b| b.zone == z.id).count();
            format!("L{} {}({count})", z.layer, z.id)
        })
        .collect();
    let mut lines = vec![header, format!("{}: {}", l.zones, zone_summary.join(" · "))];
    if !written {
        let hint_line = match lang {
            OutputLang::Sv => "TIPS: Lägg till --write för att spara arch.json (eller --json för hela specifikationen).",
            OutputLang::En => "HINT: Pass --write to save arch.json (or --json for the full specification).",
        };
        lines.push(hint_line.to_string());
    }
    let budget_hint = if lang == OutputLang::Sv {
        "använd --json"
    } else {
        "use --json"
    };
    (lines, budget_hint)
}

pub(super) fn localize_finding_message(rule: &str, msg: &str, lang: OutputLang) -> String {
    if lang == OutputLang::Sv {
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
            "Fil saknar byggkloss i arch.json" => "File lacks block in arch.json".to_string(),
            "Okänd fil utanför byggklossarna (drift-inkorg)" => {
                "Unmapped file outside blocks (drift inbox)".to_string()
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
        "possible_duplicate" => msg.replacen(
            "Möjlig dubblettsymbol ",
            "Possible duplicate symbol ",
            1,
        )
        .replace(" i flera klossar: ", " across blocks: "),
        "orphan_doc" => msg.replacen(
            "Föräldralöst dokument utanför docs[] i arch.json: ",
            "Orphan document outside docs[] in arch.json: ",
            1,
        ),
        "stale_doc_ref" => msg
            .replacen("Dokument '", "Document '", 1)
            .replace("' refererar till saknad fil: ", "' references missing file: "),
        "pure_global_state" => msg
            .replacen("Dolt globalt/delat tillstånd ", "Hidden global/shared state ", 1)
            .replace(" på rad ", " on line ")
            .replace(" i ren kloss ('pure'): ", " in pure block ('pure'): "),
        "pure_env_state" => msg
            .replacen("Dold klocka/slump/miljö ", "Hidden clock/random/env ", 1)
            .replace(" på rad ", " on line ")
            .replace(" i ren kloss ('pure'): ", " in pure block ('pure'): "),
        _ => msg.to_string(),
    }
}

pub(super) fn localize_path_reason(rule: &str, detail: &str, lang: OutputLang) -> String {
    if lang == OutputLang::Sv {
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

