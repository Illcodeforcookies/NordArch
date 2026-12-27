import { bindPanelLocationAndRefEvents } from "./contracts.js";
import { esc, t } from "./i18n.js";

let stateReqSeq = 0;

function normalizeKind(raw) {
  return raw === "global" || raw === "env" || raw === "flags" || raw === "all" ? raw : "default";
}

function kindLabel(kind, lang) {
  const known = new Set(["global_mutable", "global_shared", "env_clock_random", "flag_cluster"]);
  if (known.has(kind)) return t(lang, `state.kind_${kind}`);
  return String(kind || "");
}

export async function loadStateAudit(appState, syncView) {
  const kind = normalizeKind(appState.stateKind);
  const pureOnly = Boolean(appState.statePureOnly);
  const startProject = appState.model?.project || "";
  const reqId = ++stateReqSeq;
  const prev = appState.stateAudit || {};
  appState.stateAudit = {
    loading: true,
    error: null,
    report: prev.report && prev.report.project === startProject ? prev.report : null,
  };
  syncView();
  try {
    const url = `/api/state?kind=${encodeURIComponent(kind)}&pure=${pureOnly ? "1" : "0"}&limit=200`;
    const res = await fetch(url, { cache: "no-store" });
    const data = await res.json().catch(() => ({}));
    if (reqId !== stateReqSeq || (appState.model?.project || "") !== startProject) return;
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    appState.stateAudit = {
      loading: false,
      error: null,
      report: data.report || null,
    };
  } catch (err) {
    if (reqId !== stateReqSeq || (appState.model?.project || "") !== startProject) return;
    appState.stateAudit = {
      loading: false,
      error: err.message,
      report: null,
    };
  }
  syncView();
}

function buildStateMissionPrompt(project, entry, lang = "sv") {
  if (!entry) return "";
  const isEn = lang === "en";
  const loc = `${entry.path}:${entry.line}`;
  const kind = kindLabel(entry.kind, lang);
  const blockTag = entry.block_id || (isEn ? "unmapped" : "omappad");
  const detail = entry.kind === "flag_cluster" && entry.count > 0
    ? (entry.detail ? `${entry.count} bools (${entry.detail})` : `${entry.count} bools`)
    : (entry.detail && entry.detail !== entry.name ? entry.detail : "");

  const header = isEn
    ? `EXPLICIT STATE MISSION (${project}) — ${blockTag} · ${loc}`
    : `TILLSTÅNDSUPPDRAG (${project}) — ${blockTag} · ${loc}`;
  const whatLine = isEn
    ? `- Signal: ${kind} — \`${entry.name}\`${detail ? ` (${detail})` : ""}${entry.is_pure_violation ? " [PURE VIOLATION]" : ""}`
    : `- Signal: ${kind} — \`${entry.name}\`${detail ? ` (${detail})` : ""}${entry.is_pure_violation ? " [PURE-BROTT]" : ""}`;

  let guidance;
  if (entry.kind === "global_mutable" || entry.kind === "global_shared") {
    guidance = isEn
      ? "- Goal: Remove hidden global/shared mutable state or inject it explicitly via function parameters / a local owner struct."
      : "- Mål: Ta bort dolt globalt/delat muterbart tillstånd eller skicka in det explicit via parametrar / en tydlig ägarstruktur.";
  } else if (entry.kind === "env_clock_random") {
    guidance = isEn
      ? "- Goal: Move clock, random, or environment reads to the outer boundary (adapter/shell) and pass the plain value into core logic."
      : "- Mål: Flytta läsning av klocka, slump eller miljövariabel till ytterlagret och skicka in värdet explicit till kärnan.";
  } else {
    guidance = isEn
      ? "- Goal: Check whether mutually exclusive booleans represent an implicit state machine; if so, replace them with one explicit enum/mode."
      : "- Mål: Kontrollera om flaggorna egentligen beskriver ett dolt läge; ersätt i så fall ömsesidigt uteslutande flaggor med ett enda explicit läge (enum).";
  }

  const verify = isEn
    ? "Rule: Read the file before editing. Verify with `nordarch check --strict` and `nordarch state`."
    : "Regel: Läs filen före redigering. Verifiera med `nordarch check --strict` samt `nordarch state`.";

  return [header, "", whatLine, guidance, "", verify].join("\n");
}

function bindStateChrome(panelEl, handlers) {
  panelEl.querySelector("#btn-close-state")?.addEventListener("click", () => handlers.onCloseState());
  panelEl.querySelector("#btn-refresh-state")?.addEventListener("click", () => handlers.onRefreshState());
  panelEl.querySelectorAll("[data-state-kind]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const next = normalizeKind(btn.getAttribute("data-state-kind"));
      handlers.onSetStateKind(next);
    });
  });
  panelEl.querySelector("#state-pure-toggle")?.addEventListener("change", (ev) => {
    handlers.onToggleStatePureOnly(Boolean(ev.target.checked));
  });
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.getAttribute("data-jump");
      if (target) handlers.onSelectBlock(target);
    });
  });
  bindPanelLocationAndRefEvents(panelEl, handlers);
}

function renderStateCard(entry, idx, lang) {
  const isPureViolation = Boolean(entry.is_pure_violation);
  const cardCls = isPureViolation ? "red" : entry.kind === "flag_cluster" ? "neutral" : "yellow";
  const detailText = entry.kind === "flag_cluster" && entry.count > 0
    ? `${entry.count} bool${entry.detail ? `: ${entry.detail}` : ""}`
    : (entry.detail && entry.detail !== entry.name ? entry.detail : "");
  const blockChip = entry.block_id
    ? `<button type="button" class="link-chip" data-jump="${esc(entry.block_id)}">${esc(entry.block_id)}</button>`
    : `<span class="tag">${esc(t(lang, "state.unmapped"))}</span>`;
  const pureBadge = isPureViolation
    ? `<span class="tag state-pure-badge">${esc(t(lang, "state.pure_badge"))}</span>`
    : entry.is_pure
      ? `<span class="tag">pure</span>`
      : "";

  return `<div class="state-card ${cardCls}">
    <div class="state-card-head">
      ${blockChip}
      <span class="tag">${esc(kindLabel(entry.kind, lang))}</span>
      ${pureBadge}
    </div>
    <div class="state-card-name"><code>${esc(entry.name)}</code>${detailText ? ` <span class="cleanup-subpath">${esc(detailText)}</span>` : ""}</div>
    <div class="file-row state-loc-row">
      <span class="file-path" title="${esc(entry.path)}:${entry.line}">${esc(entry.path)}:${entry.line}</span>
      <span class="file-actions">
        <button type="button" class="loc-open-btn btn-copy-loc" data-copy-path="${esc(entry.path)}" data-copy-line="${entry.line}" title="${esc(t(lang, "loc.copy_title"))}">📋</button>
        <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(entry.path)}" data-open-line="${entry.line}" title="${esc(t(lang, "loc.open_title"))}">↗</button>
      </span>
    </div>
    <button type="button" class="ghost-btn hotspots-prompt-btn state-prompt-btn" data-state-idx="${idx}">${esc(t(lang, "state.copy_prompt"))}</button>
  </div>`;
}

export function renderStatePanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const kind = normalizeKind(appState.stateKind);
  const pureOnly = Boolean(appState.statePureOnly);
  const { loading = false, error = null, report = null } = appState.stateAudit || {};
  const project = report?.project || appState.model?.project || "NordArch";
  const locale = lang === "en" ? "en-US" : "sv-SE";
  const fmtNum = (n) => Number(n || 0).toLocaleString(locale);

  const gCount = fmtNum(report?.total_global ?? 0);
  const eCount = fmtNum(report?.total_env ?? 0);
  const fCount = fmtNum(report?.total_flags ?? 0);
  const pvCount = Number(report?.total_pure_violations ?? 0);

  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "state.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(t(lang, "state.title"))}</h2>
      <div class="hotspots-head-btns">
        <button id="btn-refresh-state" type="button" class="ghost-btn"${loading ? " disabled" : ""}>${esc(t(lang, "state.refresh"))}</button>
        <button id="btn-close-state" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
    </div>
    <p class="panel-summary">${esc(t(lang, "state.desc"))}</p>
    <div class="state-controls">
      <div class="segmented state-kind-group" role="group" aria-label="${esc(t(lang, "state.filter_aria"))}">
        <button type="button" class="seg-btn${kind === "default" ? " active" : ""}" data-state-kind="default"${loading ? " disabled" : ""}>${esc(t(lang, "state.filter_default"))}</button>
        <button type="button" class="seg-btn${kind === "global" ? " active" : ""}" data-state-kind="global"${loading ? " disabled" : ""}>${esc(t(lang, "state.filter_global", { n: gCount }))}</button>
        <button type="button" class="seg-btn${kind === "env" ? " active" : ""}" data-state-kind="env"${loading ? " disabled" : ""}>${esc(t(lang, "state.filter_env", { n: eCount }))}</button>
        <button type="button" class="seg-btn${kind === "flags" ? " active" : ""}" data-state-kind="flags"${loading ? " disabled" : ""}>${esc(t(lang, "state.filter_flags", { n: fCount }))}</button>
      </div>
      <label class="state-pure-check">
        <input id="state-pure-toggle" type="checkbox"${pureOnly ? " checked" : ""}${loading ? " disabled" : ""} />
        <span>${esc(t(lang, "state.pure_only"))}</span>
      </label>
    </div>
  </div>`;

  if (loading && !report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "state.loading"))}</p>`;
    return bindStateChrome(panelEl, handlers);
  }
  if (error) {
    panelEl.innerHTML = `${header}<div class="finding-card red"><strong>${esc(t(lang, "state.error_title"))}</strong><div class="cleanup-subpath">${esc(error)}</div></div>`;
    return bindStateChrome(panelEl, handlers);
  }

  const findings = Array.isArray(report?.findings) ? report.findings : [];
  const summaryHtml = `<div class="hotspots-chips">
    <span class="tag${pvCount > 0 ? " hotspots-chip-high" : ""}">${esc(t(lang, "state.sum_pure", { n: fmtNum(pvCount) }))}</span>
    <span class="tag">${esc(t(lang, "state.sum_global", { n: gCount }))}</span>
    <span class="tag">${esc(t(lang, "state.sum_env", { n: eCount }))}</span>
    <span class="tag">${esc(t(lang, "state.sum_flags", { n: fCount }))}</span>
  </div>`;
  const flagHintHtml = kind === "default" && Number(report?.total_flags ?? 0) > 0
    ? `<p class="cleanup-subpath state-hint">${esc(t(lang, "state.flags_hint", { n: fCount }))}</p>`
    : "";

  if (!findings.length) {
    panelEl.innerHTML = `${header}${summaryHtml}${flagHintHtml}<p class="panel-summary">${esc(t(lang, "state.empty"))}</p>`;
    return bindStateChrome(panelEl, handlers);
  }

  const cardsHtml = findings.map((entry, idx) => renderStateCard(entry, idx, lang)).join("");
  const truncHtml = report?.truncated
    ? `<p class="cleanup-subpath">${esc(t(lang, "state.truncated", { shown: fmtNum(findings.length), total: fmtNum(report.total_matched ?? findings.length) }))}</p>`
    : "";

  panelEl.innerHTML = `${header}${summaryHtml}${flagHintHtml}<div class="hotspots-list">${cardsHtml}</div>${truncHtml}`;
  bindStateChrome(panelEl, handlers);
  panelEl.querySelectorAll(".state-prompt-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = Number(btn.getAttribute("data-state-idx"));
      const entry = findings[idx];
      if (!entry) return;
      const prompt = buildStateMissionPrompt(project, entry, lang);
      if (prompt) handlers.onCopyMission(prompt);
    });
  });
}
