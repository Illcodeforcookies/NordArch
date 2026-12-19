import { esc, t } from "./i18n.js";

function buildDecouplePrompt(report, lang = "sv") {
  const isEn = lang === "en";
  if (!report || !report.exists) return "";
  const lines = [
    isEn
      ? `Goal: Decouple or remove the dependency ${report.from_block} -> ${report.to_block} in ${report.project}.`
      : `Mål: Minska eller kapa kopplingen ${report.from_block} -> ${report.to_block} i ${report.project}.`,
  ];
  if ((report.violation_reasons || []).length > 0) {
    lines.push(isEn ? "\nRule violations:" : "\nRegelbrott:");
    for (const r of report.violation_reasons) {
      lines.push(`- ${r}`);
    }
  }
  lines.push(isEn ? "\nExact file links and symbols:" : "\nExakta filkopplingar och symboler:");
  for (const link of (report.links || []).slice(0, 12)) {
    const syms = (link.symbols || [])
      .slice(0, 6)
      .map((s) => (s.to_line ? `${s.name}:L${s.to_line}` : s.name))
      .join(", ");
    const symPart = syms ? ` (${syms})` : "";
    const viaPart = (link.via_reexport || []).length ? ` [via ${link.via_reexport.join(" -> ")}]` : "";
    lines.push(`- ${link.from_file} -> ${link.to_file}${symPart}${viaPart}`);
  }
  if ((report.links || []).length > 12) {
    lines.push(
      isEn
        ? `- (+${report.links.length - 12} more; run nordarch why ${report.from_block} ${report.to_block} --json)`
        : `- (+${report.links.length - 12} fler; kör nordarch why ${report.from_block} ${report.to_block} --json)`
    );
  }
  lines.push(
    isEn
      ? `\nRule: Read the affected files before editing, keep architecture rules clean, run tests, then verify with \`nordarch check --strict\` and \`nordarch why ${report.from_block} ${report.to_block}\`.`
      : `\nRegel: Läs filerna före redigering, behåll rena arkitekturgränser, kör testerna och verifiera med \`nordarch check --strict\` samt \`nordarch why ${report.from_block} ${report.to_block}\`.`
  );
  return lines.join("\n");
}

export async function loadEdgeDetailState(appState, fromId, toId, syncView) {
  if (!fromId || !toId) return;
  appState.edgeState = { loading: true, error: null, report: null };
  syncView();
  try {
    const url = `/api/edge?from=${encodeURIComponent(fromId)}&to=${encodeURIComponent(toId)}`;
    const res = await fetch(url, { cache: "no-store" });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    if (appState.selectedEdge?.from !== fromId || appState.selectedEdge?.to !== toId) return;
    appState.edgeState = { loading: false, error: null, report: data };
  } catch (err) {
    if (appState.selectedEdge?.from !== fromId || appState.selectedEdge?.to !== toId) return;
    appState.edgeState = { loading: false, error: err.message, report: null };
  }
  syncView();
}

function renderStatusBadge(report, lang) {
  if (report.in_cycle) {
    return `<span class="badge badge-health red">${esc(t(lang, "edge.status_cycle"))}</span>`;
  }
  if (report.has_violation) {
    return `<span class="badge badge-health red">${esc(t(lang, "edge.status_violation"))}</span>`;
  }
  if (!report.exists) {
    return `<span class="badge badge-health yellow">${esc(t(lang, "edge.status_none"))}</span>`;
  }
  return `<span class="badge badge-health green">${esc(t(lang, "edge.status_ok"))}</span>`;
}

export function renderEdgePanel(panelEl, selectedEdge, edgeState, lang, handlers) {
  const fromId = selectedEdge?.from || "";
  const toId = selectedEdge?.to || "";
  const { loading = false, error = null, report = null } = edgeState || {};
  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "edge.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(fromId)} → ${esc(toId)}</h2>
      <button id="btn-close-edge" type="button">${esc(t(lang, "panel.back"))}</button>
    </div>
    ${report ? renderStatusBadge(report, lang) : ""}
  </div>`;

  if (loading && !report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "edge.loading"))}</p>`;
    panelEl.querySelector("#btn-close-edge")?.addEventListener("click", () => handlers.onCloseEdge());
    return;
  }
  if (error) {
    panelEl.innerHTML = `${header}<div class="finding-card red">${esc(error)}</div>`;
    panelEl.querySelector("#btn-close-edge")?.addEventListener("click", () => handlers.onCloseEdge());
    return;
  }
  if (!report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "edge.empty"))}</p>`;
    panelEl.querySelector("#btn-close-edge")?.addEventListener("click", () => handlers.onCloseEdge());
    return;
  }

  const endpointsHtml = `<div class="section-block edge-endpoints">
    <button type="button" class="link-chip" data-jump="${esc(report.from_block)}">${esc(report.from_block)} (${esc(report.from_zone)})</button>
    <span class="edge-arrow-sep">→</span>
    <button type="button" class="link-chip" data-jump="${esc(report.to_block)}">${esc(report.to_block)} (${esc(report.to_zone)})</button>
  </div>`;

  const reasonsHtml = (report.violation_reasons || []).length
    ? `<div class="section-block">${report.violation_reasons
        .map((r) => `<div class="finding-card red">${esc(r)}</div>`)
        .join("")}</div>`
    : "";

  const redundantTag = report.redundant
    ? `<span class="tag">${esc(t(lang, "edge.redundant"))}</span>`
    : "";
  const summaryHtml = `<div class="section-block">
    <div class="cleanup-summary-row">
      <span class="tag">${esc(t(lang, "edge.sum_links", { n: report.file_link_count || 0 }))}</span>
      <span class="tag">${esc(t(lang, "edge.sum_symbols", { n: report.symbol_count || 0 }))}</span>
      ${redundantTag}
    </div>
    <button id="btn-copy-edge-prompt" type="button" class="primary-btn"${!report.exists ? " disabled" : ""}>${esc(t(lang, "edge.copy_prompt"))}</button>
  </div>`;

  const links = report.links || [];
  const linksHtml = links.length
    ? links
        .map((link) => {
          const vTags = (link.violations || [])
            .map((v) => `<span class="badge badge-health red">${esc(v)}</span>`)
            .join("");
          const viaHtml = (link.via_reexport || []).length
            ? `<div class="panel-summary">${esc(t(lang, "edge.via_label", { via: link.via_reexport.join(" → ") }))}</div>`
            : "";
          const symsHtml = (link.symbols || []).length
            ? `<div class="edge-sym-list">${link.symbols
                .map((s) => {
                  const lineBtn = s.to_line
                    ? `<button type="button" class="contract-line loc-btn btn-copy-loc" data-copy-path="${esc(link.to_file)}" data-copy-line="${s.to_line}" title="${esc(t(lang, "loc.copy_title"))}">L${s.to_line}</button>
                       <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(link.to_file)}" data-open-line="${s.to_line}" title="${esc(t(lang, "loc.open_title"))}">↗</button>`
                    : "";
                  const kindTag = s.kind ? `<span class="tag">${esc(s.kind)}</span>` : "";
                  return `<div class="edge-sym-row">${lineBtn}${kindTag}<strong>${esc(s.name)}</strong></div>`;
                })
                .join("")}</div>`
            : `<p class="panel-summary">${esc(t(lang, "edge.no_symbols"))}</p>`;

          return `<div class="edge-link-card${(link.violations || []).length ? " is-violation" : ""}">
            <div class="file-row">
              <button type="button" class="loc-btn btn-copy-loc file-path" data-copy-path="${esc(link.from_file)}" data-copy-line="1" title="${esc(t(lang, "loc.copy_title"))}">${esc(link.from_file)}</button>
              <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(link.from_file)}" data-open-line="1" title="${esc(t(lang, "loc.open_title"))}">↗</button>
            </div>
            <div class="file-row">
              <span class="edge-to-arrow">↳</span>
              <button type="button" class="loc-btn btn-copy-loc file-path" data-copy-path="${esc(link.to_file)}" data-copy-line="1" title="${esc(t(lang, "loc.copy_title"))}">${esc(link.to_file)}</button>
              <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(link.to_file)}" data-open-line="1" title="${esc(t(lang, "loc.open_title"))}">↗</button>
            </div>
            ${vTags ? `<div class="chip-list">${vTags}</div>` : ""}
            ${viaHtml}
            ${symsHtml}
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "edge.empty"))}</p>`;

  panelEl.innerHTML = `${header}${endpointsHtml}${reasonsHtml}${summaryHtml}
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "edge.links_title", { n: links.length }))}</h3>
      ${linksHtml}
    </div>`;

  panelEl.querySelector("#btn-close-edge")?.addEventListener("click", () => handlers.onCloseEdge());
  panelEl.querySelector("#btn-copy-edge-prompt")?.addEventListener("click", () => {
    const prompt = buildDecouplePrompt(report, lang);
    if (prompt) handlers.onCopyMission(prompt);
  });
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
  panelEl.querySelectorAll(".btn-copy-loc").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onCopyLoc?.(btn.getAttribute("data-copy-path"), Number(btn.getAttribute("data-copy-line") || 1));
    });
  });
  panelEl.querySelectorAll(".btn-open-loc").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onOpenLoc?.(btn.getAttribute("data-open-path"), Number(btn.getAttribute("data-open-line") || 1));
    });
  });
}
