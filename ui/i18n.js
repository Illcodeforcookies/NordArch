import { FAS7_DICT } from "./i18n_fas7.js";
import { HEAT_DICT } from "./i18n_heat.js";
import { LENS_DICT } from "./i18n_lenses.js";
import { V2_DICT } from "./i18n_v2.js";

const DICT = {
  sv: {
    "doc.title": "NordArch — Fast Stadsplan",
    "loading": "Laddar…",
    "badge.readonly": "Skrivskyddat",
    "badge.readonly.title": "Skrivskyddat läge mot externt projekt (--root)",
    "zoom.system": "System",
    "zoom.city": "Stadsplan",
    "btn.problems": "Bara problem",
    "btn.problems.title": "Visa bara röda regelbrott och gula varningar",
    "btn.detours": "Dölj omvägar",
    "btn.detours.title": "Dölj transitivt redundanta omvägspilar",
    "btn.drift": "Inkorg",
    "btn.drift.title": "Morgonfack: godkänn/avslå AI-förslag och okända filer",
    "btn.docs": "Dokument",
    "btn.docs.title": "Visa indexerade arkitekturdokument",
    "btn.search": "Sök…",
    "btn.search.title": "Öppna sök-strålkastare (Ctrl+K)",
    "btn.fit": "Passa in",
    "btn.fit.title": "Passa in hela kartan i fönstret",
    "btn.reset": "Återställ",
    "btn.reset.title": "Återställ kvarterens sparade positioner",
    "btn.theme": "Färgblind",
    "btn.theme.title": "Växla färgblind-säker palett (Okabe–Ito) + tydliga symboler",
    "theme.on": "Färgblind-säkert läge aktiverat (blå/amber/magenta + symboler)",
    "banner.clear": "Rensa",
    "banner.spotlight": "1-hopps strålkastare: {id}",
    "banner.zone": "Zonfokus: {name}",
    "legend.ok": "OK",
    "legend.yellow": "Varning",
    "legend.red": "Brott",
    "legend.cycle": "Cirkel",
    "legend.dep": "Beroende",
    "legend.lines": "Lång fil",
    "legend.bus": "Grundplatta",
    "legend.drag": "Dra kvarter",
    "spotlight.placeholder": "Sök byggkloss, zon, fil, symbol, dokument eller tagg…",
    "spotlight.meta": "{count} träffar ({ms} ms)",
    "spotlight.hint.doc": "dokument · {path}",
    "spotlight.hint.sym": "symbol i {zone}",
    "spotlight.hint.file": "fil i {zone}",
    "spotlight.hint.tag": "tagg i {zone}",
    "health.green": "Grön",
    "health.red_n": "{n} röda",
    "health.yellow_n": "{n} gula",
    "status.planned": "Planerad",
    "status.red": "Regelbrott",
    "status.yellow": "Varning",
    "status.green": "Grön",
    "panel.loading": "Laddar arkitekturmodell…",
    "panel.back": "Tillbaka",
    "drift.kicker": "Drift · Morgonfack (godkänn eller avslå)",
    "drift.title": "Drift-inkorg ({n})",
    "drift.desc": "Förslag från AI-agenter och okända filer utanför <code>docs/arch.json</code>.",
    "drift.empty": "Inga okända filer utanför byggklossarna.",
    "drift.proposals": "Inkomna AI-förslag ({n})",
    "drift.proposals.empty": "Inga väntande AI-förslag i .nordarch/proposals/.",
    "drift.unmapped": "Okända filer ({n})",
    "drift.approve": "✓ Godkänn",
    "drift.reject": "✕ Avslå",
    "drift.rejected_badge": "Avslagen",
    "drift.no_blocks": "Ingen kloss finns ännu",
    "actions.title": "Snabbåtgärder (atomisk patch)",
    "actions.new_block": "+ Ny planerad kloss",
    "actions.new_matrix": "+ Lägg till kantfall",
    "actions.drift": "✓ Godkänn / ✕ Avslå drift ({n})",
    "action.readonly_hint": "Inaktiverad i skrivskyddat läge (--root)",
    "action.readonly_toast": "Skrivskyddat läge (--root) — skrivande åtgärder är avstängda",
    "action.block_saved": "Kloss '{id}' sparad till docs/arch.json",
    "action.matrix_saved": "Kantfall sparat i matris '{matrix}'",
    "action.drift_approved": "'{target}' mappad till kloss '{block}'",
    "action.drift_rejected": "'{target}' markerad som avslagen drift",
    "action.prop_approved": "Förslag '{id}' godkänt och tillämpat",
    "action.prop_rejected": "Förslag '{id}' avslaget och borttaget",
    "modal.cancel": "Avbryt",
    "modal.status.active": "Aktiv",
    "modal.status.deprecated": "Utgående",
    "modal.block.title": "Ny byggkloss i docs/arch.json",
    "modal.block.id": "Kloss-ID",
    "modal.block.id_ph": "t.ex. auth_gate",
    "modal.block.zone": "Zon / Kvarter",
    "modal.block.status": "Status",
    "modal.block.tags": "Taggar (komma)",
    "modal.block.tags_ph": "pure, api",
    "modal.block.summary": "Sammanfattning",
    "modal.block.summary_ph": "Kort rollbeskrivning (1 mening)",
    "modal.block.paths": "Sökvägar (valfri för planerad)",
    "modal.block.paths_ph": "src/auth*.rs",
    "modal.block.facade": "Fasadfil (valfri)",
    "modal.block.facade_ph": "src/auth.rs",
    "modal.block.save": "Spara kloss",
    "modal.matrix.title": "Lägg till kantfall i docs/arch.json",
    "modal.matrix.select": "Matris",
    "modal.matrix.new_option": "+ Skapa ny matris…",
    "modal.matrix.new_id": "Nytt matris-ID",
    "modal.matrix.new_id_ph": "edges",
    "modal.matrix.new_name": "Matrisnamn",
    "modal.matrix.new_name_ph": "Kantfall",
    "modal.matrix.owner": "Ägarkloss",
    "modal.matrix.row": "Rad (händelse)",
    "modal.matrix.col": "Kolumn (läge)",
    "modal.matrix.new_row": "+ Ny rad…",
    "modal.matrix.new_col": "+ Ny kolumn…",
    "modal.matrix.row_ph": "T.ex. Tom indata",
    "modal.matrix.col_ph": "T.ex. Standardläge",
    "modal.matrix.expect": "Förväntad reaktion",
    "modal.matrix.expect_ph": "Vad måste hända deterministiskt?",
    "modal.matrix.test": "Testfil (valfri)",
    "modal.matrix.test_ph": "tests/edge_tests.rs",
    "modal.matrix.save": "Spara kantfall",
    "docs.kicker": "Dokumentindex · Snabbkatalog",
    "docs.title": "Dokument ({n})",
    "docs.desc": "Registrerade dokument i <code>docs/arch.json</code> med automatiskt skannade rubriker.",
    "docs.empty": "Inga dokument registrerade i <code>docs/arch.json</code> ännu.",
    "docs.missing": "Saknas på disk",
    "docs.lines": "{n} r",
    "overview.kicker": "Systemöversikt",
    "overview.counts": "{r} röda · {y} gula",
    "overview.tip": "Klicka på en kloss i stadsplanen för Nivå 3-klosskort, eller tryck <kbd>Ctrl+K</kbd>. Dra kvarterens ⋮⋮-rubrik för att möblera om.",
    "overview.metrics": "Nyckeltal",
    "overview.m.zones": "Zoner / Kvarter",
    "overview.m.blocks": "Byggklossar",
    "overview.m.files": "Källfiler",
    "overview.m.docs": "Dokument",
    "overview.m.detours": "Rensade omvägar",
    "exclude.section": "Undantagna sökvägar ({n})",
    "exclude.hint": "Tredjepartskod eller genererade mappar som hoppas över helt i skanning och regler.",
    "exclude.empty": "Inga undantagna sökvägar ännu.",
    "exclude.input_ph": "t.ex. src/Mangd.Clipper2/**",
    "exclude.add_btn": "+ Undanta",
    "exclude.remove_btn": "✕ Ta bort",
    "exclude.added_toast": "Undantag tillagt: {pattern}",
    "exclude.removed_toast": "Undantag borttaget: {pattern}",
    "exclude.drift_folder_btn": "Undanta mapp",
    "exclude.drift_file_btn": "Undanta fil",
    "exclude.drift_title": "Lägg till {pattern} i meta.exclude_paths så dessa filer hoppas över helt",
    "overview.bus": "Grundplatta & Nav",
    "overview.bus.empty": "Inga delade nav registrerade.",
    "overview.bus.more": "+{n} övriga",
    "overview.docs": "Dokument ({n})",
    "overview.findings": "Senaste fynd ({n})",
    "overview.findings.empty": "Inga regelbrott eller varningar just nu.",
    "block.kicker": "Nivå 3 · Klosskort · {zone} (Lager {layer})",
    "block.impact": "Sprängradie: {n}",
    "block.files": "Filer ({n})",
    "block.facade": "Fasad 🔒 {path}",
    "block.files.empty": "Inga matchade filer på disk ännu.",
    "block.findings": "Fynd ({n})",
    "block.findings.empty": "Inga fynd i denna byggkloss.",
    "block.ego": "1-hopps ego-läge",
    "block.callers": "Anropas av ({n}):",
    "block.callers.empty": "Inga direkta anropare",
    "block.deps": "Pratar med ({n}):",
    "block.deps.empty": "Inga utgående beroenden",
    "block.docs": "Dokument ({n})",
    "block.flows": "Flöden ({n})",
    "block.matrix": "Kantfall ({n})",
    "block.matrix.missing": "Saknar test",
    "block.symbols": "Symboler ({n})",
    "mission.title": "AI-uppdrag (~{n} tokens)",
    "mission.multi": "{n} valda",
    "mission.hint": "Shift+Klick: välj upp till 3",
    "mission.copy": "Kopiera AI-uppdrag",
    "mission.copied": "AI-uppdrag kopierat till urklipp",
    "mission.blocked": "AI-uppdrag skapat (urklipp blockerat)",
    "layout.readonly_toast": "Skrivskyddat läge — kvartersflytt sparas bara lokalt i sessionen",
    "layout.saved": "Layout sparad till docs/arch.layout.json",
    "layout.updated": "Layout uppdaterad",
    "layout.reset_ok": "Layout återställd",
    "layout.reset_err": "Kunde inte återställa layout på disk",
    "lang.saved": "Språk ändrat till svenska",
  },
  en: {
    "doc.title": "NordArch — City Plan",
    "loading": "Loading…",
    "badge.readonly": "Read-only",
    "badge.readonly.title": "Read-only mode against external project (--root)",
    "zoom.system": "System",
    "zoom.city": "City Plan",
    "btn.problems": "Problems only",
    "btn.problems.title": "Show only red violations and yellow warnings",
    "btn.detours": "Hide detours",
    "btn.detours.title": "Hide transitively redundant shortcut edges",
    "btn.drift": "Inbox",
    "btn.drift.title": "Morning inbox: approve/reject AI proposals and unmapped files",
    "btn.docs": "Docs",
    "btn.docs.title": "Show indexed architecture documents",
    "btn.search": "Search…",
    "btn.search.title": "Open search spotlight (Ctrl+K)",
    "btn.fit": "Fit view",
    "btn.fit.title": "Fit entire map into window",
    "btn.reset": "Reset",
    "btn.reset.title": "Reset saved zone positions",
    "btn.theme": "Colorblind",
    "btn.theme.title": "Toggle colorblind-safe palette (Okabe–Ito) + distinct symbols",
    "theme.on": "Colorblind-safe palette enabled (blue/amber/magenta + symbols)",
    "banner.clear": "Clear",
    "banner.spotlight": "1-hop spotlight: {id}",
    "banner.zone": "Zone focus: {name}",
    "legend.ok": "OK",
    "legend.yellow": "Warning",
    "legend.red": "Violation",
    "legend.cycle": "Cycle",
    "legend.dep": "Dependency",
    "legend.lines": "Long file",
    "legend.bus": "Foundation",
    "legend.drag": "Drag zone",
    "spotlight.placeholder": "Search block, zone, file, symbol, doc or tag…",
    "spotlight.meta": "{count} hits ({ms} ms)",
    "spotlight.hint.doc": "doc · {path}",
    "spotlight.hint.sym": "symbol in {zone}",
    "spotlight.hint.file": "file in {zone}",
    "spotlight.hint.tag": "tag in {zone}",
    "health.green": "Green",
    "health.red_n": "{n} red",
    "health.yellow_n": "{n} yellow",
    "status.planned": "Planned",
    "status.red": "Violation",
    "status.yellow": "Warning",
    "status.green": "Green",
    "panel.loading": "Loading architecture model…",
    "panel.back": "Back",
    "drift.kicker": "Drift · Quarantine Inbox (approve or reject)",
    "drift.title": "Drift Inbox ({n})",
    "drift.desc": "AI proposals and unmapped files outside <code>docs/arch.json</code>.",
    "drift.empty": "No unmapped files outside blocks.",
    "drift.proposals": "Incoming AI proposals ({n})",
    "drift.proposals.empty": "No pending AI proposals in .nordarch/proposals/.",
    "drift.unmapped": "Unmapped files ({n})",
    "drift.approve": "✓ Approve",
    "drift.reject": "✕ Reject",
    "drift.rejected_badge": "Rejected",
    "drift.no_blocks": "No blocks yet",
    "actions.title": "Quick Actions (atomic patch)",
    "actions.new_block": "+ New planned block",
    "actions.new_matrix": "+ Add edge case",
    "actions.drift": "✓ Approve / ✕ Reject drift ({n})",
    "action.readonly_hint": "Disabled in read-only mode (--root)",
    "action.readonly_toast": "Read-only mode (--root) — write actions are disabled",
    "action.block_saved": "Block '{id}' saved to docs/arch.json",
    "action.matrix_saved": "Edge case saved in matrix '{matrix}'",
    "action.drift_approved": "'{target}' mapped to block '{block}'",
    "action.drift_rejected": "'{target}' marked as rejected drift",
    "action.prop_approved": "Proposal '{id}' approved and applied",
    "action.prop_rejected": "Proposal '{id}' rejected and removed",
    "modal.cancel": "Cancel",
    "modal.status.active": "Active",
    "modal.status.deprecated": "Deprecated",
    "modal.block.title": "New Building Block in docs/arch.json",
    "modal.block.id": "Block ID",
    "modal.block.id_ph": "e.g. auth_gate",
    "modal.block.zone": "Zone / District",
    "modal.block.status": "Status",
    "modal.block.tags": "Tags (comma-separated)",
    "modal.block.tags_ph": "pure, api",
    "modal.block.summary": "Summary",
    "modal.block.summary_ph": "Short responsibility description (1 sentence)",
    "modal.block.paths": "Paths (optional for planned)",
    "modal.block.paths_ph": "src/auth*.rs",
    "modal.block.facade": "Facade file (optional)",
    "modal.block.facade_ph": "src/auth.rs",
    "modal.block.save": "Save block",
    "modal.matrix.title": "Add Edge Case in docs/arch.json",
    "modal.matrix.select": "Matrix",
    "modal.matrix.new_option": "+ Create new matrix…",
    "modal.matrix.new_id": "New matrix ID",
    "modal.matrix.new_id_ph": "edges",
    "modal.matrix.new_name": "Matrix name",
    "modal.matrix.new_name_ph": "Edge cases",
    "modal.matrix.owner": "Owner block",
    "modal.matrix.row": "Row (scenario)",
    "modal.matrix.col": "Column (mode)",
    "modal.matrix.new_row": "+ New row…",
    "modal.matrix.new_col": "+ New column…",
    "modal.matrix.row_ph": "E.g. Empty input",
    "modal.matrix.col_ph": "E.g. Default mode",
    "modal.matrix.expect": "Expected reaction",
    "modal.matrix.expect_ph": "What must happen deterministically?",
    "modal.matrix.test": "Test file (optional)",
    "modal.matrix.test_ph": "tests/edge_tests.rs",
    "modal.matrix.save": "Save edge case",
    "docs.kicker": "Document Index · Quick Catalog",
    "docs.title": "Documents ({n})",
    "docs.desc": "Registered documents in <code>docs/arch.json</code> with scanned headings.",
    "docs.empty": "No documents registered in <code>docs/arch.json</code> yet.",
    "docs.missing": "Missing on disk",
    "docs.lines": "{n} l",
    "overview.kicker": "System Overview",
    "overview.counts": "{r} red · {y} yellow",
    "overview.tip": "Click any block on the map for its Level 3 card, or press <kbd>Ctrl+K</kbd>. Drag zone ⋮⋮ headers to rearrange.",
    "overview.metrics": "Key Metrics",
    "overview.m.zones": "Zones / Districts",
    "overview.m.blocks": "Building Blocks",
    "overview.m.files": "Source Files",
    "overview.m.docs": "Documents",
    "overview.m.detours": "Pruned Detours",
    "exclude.section": "Excluded paths ({n})",
    "exclude.hint": "Third-party code or generated folders skipped completely by scanning and rules.",
    "exclude.empty": "No excluded paths yet.",
    "exclude.input_ph": "e.g. src/Mangd.Clipper2/**",
    "exclude.add_btn": "+ Exclude",
    "exclude.remove_btn": "✕ Remove",
    "exclude.added_toast": "Excluded path added: {pattern}",
    "exclude.removed_toast": "Excluded path removed: {pattern}",
    "exclude.drift_folder_btn": "Exclude folder",
    "exclude.drift_file_btn": "Exclude file",
    "exclude.drift_title": "Add {pattern} to meta.exclude_paths to skip these files completely",
    "overview.bus": "Foundation & Hubs",
    "overview.bus.empty": "No shared hubs registered.",
    "overview.bus.more": "+{n} more",
    "overview.docs": "Documents ({n})",
    "overview.findings": "Latest Findings ({n})",
    "overview.findings.empty": "No rule violations or warnings.",
    "block.kicker": "Level 3 · Block Card · {zone} (Layer {layer})",
    "block.impact": "Blast radius: {n}",
    "block.files": "Files ({n})",
    "block.facade": "Facade 🔒 {path}",
    "block.files.empty": "No matched files on disk yet.",
    "block.findings": "Findings ({n})",
    "block.findings.empty": "No findings in this block.",
    "block.ego": "1-hop ego mode",
    "block.callers": "Called by ({n}):",
    "block.callers.empty": "No direct callers",
    "block.deps": "Depends on ({n}):",
    "block.deps.empty": "No outgoing dependencies",
    "block.docs": "Documents ({n})",
    "block.flows": "Flows ({n})",
    "block.matrix": "Edge Cases ({n})",
    "block.matrix.missing": "Missing test",
    "block.symbols": "Symbols ({n})",
    "mission.title": "AI Mission (~{n} tokens)",
    "mission.multi": "{n} selected",
    "mission.hint": "Shift+Click: select up to 3",
    "mission.copy": "Copy AI Mission",
    "mission.copied": "AI mission copied to clipboard",
    "mission.blocked": "AI mission built (clipboard blocked)",
    "layout.readonly_toast": "Read-only mode — layout moves stay in this session only",
    "layout.saved": "Layout saved to docs/arch.layout.json",
    "layout.updated": "Layout updated",
    "layout.reset_ok": "Layout reset",
    "layout.reset_err": "Failed to reset layout on disk",
    "lang.saved": "Language switched to English",
  },
};

DICT.sv = { ...DICT.sv, ...LENS_DICT.sv, ...HEAT_DICT.sv, ...FAS7_DICT.sv, ...V2_DICT.sv };
DICT.en = { ...DICT.en, ...LENS_DICT.en, ...HEAT_DICT.en, ...FAS7_DICT.en, ...V2_DICT.en };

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
  if (rule === "zone_dep" || rule === "forbid_tag_dep" || rule === "facade_bypass" || rule === "sql_boundary" || rule === "pure_global_state") return "⊘";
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
    if (msg === "Fil saknar byggkloss i arch.json") return "File lacks block in arch.json";
    if (msg === "Okänd fil utanför byggklossarna (drift-inkorg)") return "Unmapped file outside blocks (drift inbox)";
  }
  if (rule === "missing_symbol") return msg.replace(/^Officiell symbol /, "Declared symbol ").replace(" saknas i klossen ", " missing in block ");
  if (rule === "missing_doc") return msg.replace(/^Dokument /, "Document ").replace(" saknas på disk: ", " missing on disk: ");
  if (rule === "rejected_drift") {
    return msg
      .replace(/^Avslagen drift-fil finns kvar på disk: /, "Rejected drift file still on disk: ")
      .replace("(ta bort filen eller godkänn till en kloss)", "(delete file or approve to a block)");
  }
  if (rule === "parse_error") return msg.replace(/^Kunde inte parsa AST:/, "Failed to parse AST:");
  if (rule === "possible_duplicate") {
    return msg
      .replace(/^Möjlig dubblettsymbol /, "Possible duplicate symbol ")
      .replace(" i flera klossar: ", " across blocks: ");
  }
  if (rule === "orphan_doc") {
    return msg.replace(
      /^Föräldralöst dokument utanför docs\[\] i arch\.json: /,
      "Orphan document outside docs[] in arch.json: "
    );
  }
  if (rule === "stale_doc_ref") {
    return msg
      .replace(/^Dokument '/, "Document '")
      .replace("' refererar till saknad fil: ", "' references missing file: ");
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
  const dict = DICT[normalizeLang(lang)] || DICT.sv;
  let text = dict[key] ?? DICT.sv[key] ?? key;
  for (const [k, v] of Object.entries(vars)) {
    text = text.replaceAll(`{${k}}`, String(v ?? ""));
  }
  return text;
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
