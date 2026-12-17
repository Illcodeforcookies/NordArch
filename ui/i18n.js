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
    "btn.drift": "Drift",
    "btn.drift.title": "Visa okända filer utanför byggklossarna",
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
    "theme.off": "Standardpalett aktiverad",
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
    "drift.kicker": "Drift · Morgonfack (skrivskyddat i Fas 1–2.1)",
    "drift.title": "Okända filer ({n})",
    "drift.desc": "Filer under projektets rötter som inte matchar någon kloss i <code>docs/arch.json</code>.",
    "drift.empty": "Inga okända filer utanför byggklossarna.",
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
    "btn.drift": "Drift",
    "btn.drift.title": "Show unmapped files outside building blocks",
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
    "theme.off": "Default palette enabled",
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
    "drift.kicker": "Drift · Quarantine inbox (read-only)",
    "drift.title": "Unmapped files ({n})",
    "drift.desc": "Files under project roots that do not match any block in <code>docs/arch.json</code>.",
    "drift.empty": "No unmapped files outside blocks.",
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

export function normalizeLang(raw) {
  return raw === "en" ? "en" : "sv";
}

export function normalizeTheme(raw) {
  return raw === "colorblind" ? "colorblind" : "default";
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
  if (rule === "zone_dep" || rule === "forbid_tag_dep" || rule === "facade_bypass") return "⊘";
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
  if (rule === "parse_error") return msg.replace(/^Kunde inte parsa AST:/, "Failed to parse AST:");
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
}
