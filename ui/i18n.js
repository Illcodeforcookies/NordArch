function loadEmbeddedLocales() {
  if (typeof document === "undefined") return { sv: {}, en: {} };
  const el = document.getElementById("nordarch-locales");
  if (!el) return { sv: {}, en: {} };
  try {
    const parsed = JSON.parse(el.textContent || "{}");
    return {
      sv: parsed && typeof parsed.sv === "object" ? parsed.sv : {},
      en: parsed && typeof parsed.en === "object" ? parsed.en : {},
    };
  } catch (err) {
    console.error("Failed to parse #nordarch-locales:", err);
    return { sv: {}, en: {} };
  }
}

const DICT = loadEmbeddedLocales();

export function normalizeLang(raw) {
  return raw === "en" ? "en" : "sv";
}

export function esc(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

const VALID_THEMES = new Set([
  "dark",
  "nordic_pine",
  "nordic_slate",
  "nordic_blueprint",
  "default",
  "high_contrast",
  "colorblind",
]);

export function normalizeTheme(raw) {
  if (raw === "obsidian_charcoal") return "dark";
  if (raw === "nordic_paper") return "default";
  return VALID_THEMES.has(raw) ? raw : "dark";
}

export function applyTheme(theme) {
  document.documentElement.dataset.theme = normalizeTheme(theme);
}

export function statusGlyph(health, status) {
  if (status === "planned") return "◇";
  if (health === "red") return "✕";
  if (health === "yellow") return "▲";
  return "✓";
}

export function findingIcon(rule) {
  if (rule === "cycle") return "↺";
  if (
    rule === "zone_dep" ||
    rule === "forbid_tag_dep" ||
    rule === "facade_bypass" ||
    rule === "sql_boundary" ||
    rule === "pure_global_state"
  ) {
    return "⊘";
  }
  if (rule === "pure_env_state") return "◷";
  if (rule === "file_lines_limit" || rule === "file_lines_warn") return "↕";
  return "⚠";
}

export function localizeFindingMsg(rule, msg, lang) {
  if (normalizeLang(lang) !== "en" || !msg) return msg || "";
  if (rule === "cycle") return msg.replace(/^Cirkelberoende:/, "Cycle:");
  if (rule === "zone_dep") return msg.replace(" ej tillåten (", " not allowed (");
  if (rule === "forbid_tag_dep") return msg.replace(" förbjuden: ", " forbidden: ");
  if (rule === "facade_bypass") {
    return msg
      .replace(" kringgår fasaden i ", " bypasses facade of ")
      .replace("Importera fasaden ", "Import facade ")
      .replace(" i stället för ", " instead of ");
  }
  if (rule === "file_lines_limit") return msg.replace(" rader (över taket)", " lines (over limit)");
  if (rule === "file_lines_warn") return msg.replace(" rader (närmar sig taket)", " lines (approaching limit)");
  if (rule === "unmapped_file") {
    if (msg === "Fil saknar byggkloss i arch.json") return t("en", "finding.unmapped_file");
    if (msg === "Okänd fil utanför byggklossarna (drift-inkorg)") return t("en", "finding.unmapped_drift");
  }
  if (rule === "missing_symbol") {
    return msg.replace(/^Officiell symbol /, "Declared symbol ").replace(" saknas i klossen ", " missing in block ");
  }
  if (rule === "missing_doc") {
    return msg.replace(/^Dokument /, "Document ").replace(" saknas på disk: ", " missing on disk: ");
  }
  if (rule === "rejected_drift") {
    return msg
      .replace(/^Avslagen drift-fil finns kvar på disk: /, "Rejected drift file still on disk: ")
      .replace("(ta bort filen eller godkänn till en kloss)", "(delete file or approve to a block)");
  }
  if (rule === "parse_error") return msg.replace(/^Kunde inte parsa AST:/, "Failed to parse AST:");
  if (rule === "possible_duplicate") {
    return msg.replace(/^Möjlig dubblettsymbol /, "Possible duplicate symbol ").replace(" i flera klossar: ", " across blocks: ");
  }
  if (rule === "orphan_doc") {
    return msg.replace(/^Föräldralöst dokument utanför docs\[\] i arch\.json: /, "Orphan document outside docs[] in arch.json: ");
  }
  if (rule === "stale_doc_ref") {
    return msg.replace(/^Dokument '/, "Document '").replace("' refererar till saknad fil: ", "' references missing file: ");
  }
  if (rule === "unsafe_sql") {
    return msg
      .replace(/^Interpolerad sträng \(\$"..."\) i SQL-fråga på rad /, "Interpolated string ($\"...\") in SQL query on line ")
      .replace(/^Dynamisk strängsammanslagning \(\+\) i SQL-fråga på rad /, "Dynamic string concatenation (+) in SQL query on line ")
      .replace(/^string\.Format\(\.\.\.\) i SQL-fråga på rad /, "string.Format(...) in SQL query on line ")
      .replace(": använd parametriserad SQL (@param / $1) i stället.", ": use parameterized SQL (@param / $1) instead.");
  }
  if (rule === "sql_boundary") {
    return msg
      .replace(/^Databas\/SQL-kod \(/, "Database/SQL code (")
      .replace(") utanför tillåtet lagringslager (", ") outside allowed storage layer (")
      .replace("tillåtna taggar: ", "allowed tags: ")
      .replace("ej tillåten i 'pure'/'ui'-kloss", "not allowed in 'pure'/'ui' block");
  }
  if (rule === "pure_global_state") {
    return msg
      .replace(/^Dolt globalt\/delat tillstånd /, "Hidden global/shared state ")
      .replace(" på rad ", " on line ")
      .replace(" i ren kloss ('pure'): ", " in pure block ('pure'): ");
  }
  if (rule === "pure_env_state") {
    return msg
      .replace(/^Dold klocka\/slump\/miljö /, "Hidden clock/random/env ")
      .replace(" på rad ", " on line ")
      .replace(" i ren kloss ('pure'): ", " in pure block ('pure'): ");
  }
  return msg;
}

export function t(lang, key, vars = {}) {
  const dict = DICT[normalizeLang(lang)] || DICT.en;
  let text = dict[key] ?? DICT.en[key] ?? DICT.sv[key] ?? key;
  for (const [k, v] of Object.entries(vars)) {
    text = text.replaceAll(`{${k}}`, String(v ?? ""));
  }
  return text;
}

function signedNum(n) {
  const v = Number(n || 0);
  return v >= 0 ? `+${v}` : String(v);
}

export function formatWhatifSummary(report, lang) {
  if (!report) return "";
  const op = report.op;
  let opDesc = "";
  if (op && op.op === "add_edge") {
    opDesc = t(lang, "whatif.op_edge_desc", { from: op.from || "", to: op.to || "" });
  } else if (op && op.op === "move_block") {
    opDesc = t(lang, "whatif.op_move_desc", {
      block: op.block || "",
      from_zone: report.from_zone || "?",
      to_zone: op.to_zone || "",
    });
  } else {
    return report.summary || "";
  }
  return t(lang, "whatif.summary", {
    op: opDesc,
    delta_red: signedNum(report.delta_red),
    delta_yellow: signedNum(report.delta_yellow),
    cycles: (report.new_cycles || []).length,
  });
}

export function formatRemediationText(step, field, lang) {
  if (!step) return "";
  if (field === "title" && step.title_key) {
    return t(lang, step.title_key, step.i18n_args || {});
  }
  if (field === "detail") {
    if (step.detail_key) return t(lang, step.detail_key, step.i18n_args || {});
    return localizeFindingMsg(step.kind || "", step.detail || "", lang);
  }
  return step[field] || "";
}

export function formatSplitReason(report, lang) {
  if (!report) return "";
  if (report.reason_key) return t(lang, report.reason_key, report.reason_args || {});
  return report.reason || "";
}

export function applyStaticTranslations(lang) {
  const norm = normalizeLang(lang);
  document.documentElement.lang = norm;
  document.title = t(norm, "doc.title");
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    if (key) el.textContent = t(norm, key);
  });
  document.querySelectorAll("[data-i18n-title]").forEach((el) => {
    const key = el.getAttribute("data-i18n-title");
    if (key) el.setAttribute("title", t(norm, key));
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
    const key = el.getAttribute("data-i18n-placeholder");
    if (key) el.setAttribute("placeholder", t(norm, key));
  });
  document.querySelectorAll("[data-i18n-aria-label]").forEach((el) => {
    const key = el.getAttribute("data-i18n-aria-label");
    if (key) el.setAttribute("aria-label", t(norm, key));
  });
}
