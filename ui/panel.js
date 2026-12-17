import { buildAiMissionPrompt, defaultIntentForBlock, estimateTokens } from "./prompt.js";

function esc(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function statusLabel(health, status) {
  if (status === "planned") return "Planerad";
  if (health === "red") return "Regelbrott";
  if (health === "yellow") return "Varning";
  return "Grön";
}

function renderDriftPanel(panelEl, model, handlers) {
  const unmapped = model.unmapped_files || [];
  const rows = unmapped.length
    ? unmapped
        .map(
          (f) => `<div class="file-row">
            <span class="file-path" title="${esc(f.path)}">${esc(f.path)}</span>
            <span class="file-lines">${f.lines} r</span>
          </div>`
        )
        .join("")
    : `<p class="panel-summary">Inga okända filer utanför byggklossarna.</p>`;

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">Drift · Morgonfack (skrivskyddat i Fas 1)</div>
      <div class="panel-title-row">
        <h2 class="panel-title">Okända filer (${unmapped.length})</h2>
        <button id="btn-close-drift" type="button">Tillbaka</button>
      </div>
      <p class="panel-summary">Filer under projektets rötter som inte matchar någon kloss i <code>docs/arch.json</code>.</p>
    </div>
    <div class="section-block">${rows}</div>
  `;
  panelEl.querySelector("#btn-close-drift")?.addEventListener("click", () => handlers.onCloseDrift());
}

function renderOverviewPanel(panelEl, model, handlers) {
  const topProblems = (model.findings || []).slice(0, 6);
  const problemHtml = topProblems.length
    ? topProblems
        .map((f) => {
          const where = f.path || f.block_id;
          const loc = where ? `<span class="tag">${esc(where)}</span> ` : "";
          return `<div class="finding-card ${f.severity === "red" ? "red" : "yellow"}">
            ${loc}<strong>${esc(f.rule)}</strong>: ${esc(f.message)}
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">Inga regelbrott eller varningar just nu.</p>`;

  const busBlocks = (model.blocks || [])
    .filter((b) => b.is_bus)
    .sort((a, b) => b.callers.length - a.callers.length || a.id.localeCompare(b.id));
  const shownBus = busBlocks.slice(0, 8);
  const extraBus = busBlocks.length > 8 ? `<span class="tag">+${busBlocks.length - 8} övriga</span>` : "";
  const busHtml = shownBus.length
    ? shownBus
        .map(
          (b) => `<button type="button" class="link-chip" data-jump="${esc(b.id)}">[${esc(b.port_code || "GP")}] ${esc(b.id)} (${b.callers.length} in)</button>`
        )
        .join("") + extraBus
    : `<span class="panel-summary">Inga delade nav registrerade.</span>`;

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">Systemöversikt</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(model.project)}</h2>
        <span class="badge badge-health ${model.red_count > 0 ? "red" : model.yellow_count > 0 ? "yellow" : "green"}">
          ${model.red_count} röda · ${model.yellow_count} gula
        </span>
      </div>
      <p class="panel-summary">Klicka på en kloss i stadsplanen för Nivå 3-klosskort, eller tryck <kbd>Ctrl+K</kbd>. Dra kvarterens ⋮⋮-rubrik för att möblera om.</p>
    </div>
    <div class="section-block">
      <h3 class="section-title">Nyckeltal</h3>
      <div class="file-row"><span>Zoner / Kvarter</span><strong>${model.zones.length}</strong></div>
      <div class="file-row"><span>Byggklossar</span><strong>${model.block_count}</strong></div>
      <div class="file-row"><span>Källfiler</span><strong>${model.file_count}</strong></div>
      <div class="file-row"><span>Rensade omvägar</span><strong>${model.redundant_edge_count}</strong></div>
    </div>
    <div class="section-block">
      <h3 class="section-title">Grundplatta & Nav</h3>
      <div class="chip-list">${busHtml}</div>
    </div>
    <div class="section-block">
      <h3 class="section-title">Senaste fynd (${(model.findings || []).length})</h3>
      ${problemHtml}
    </div>
  `;
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
}

function renderBlockPanel(panelEl, model, selectedIds, customIntent, handlers) {
  const blocksById = new Map((model.blocks || []).map((b) => [b.id, b]));
  const primary = blocksById.get(selectedIds[0]);
  if (!primary) {
    renderOverviewPanel(panelEl, model, handlers);
    return;
  }

  const intentValue = customIntent !== null ? customIntent : defaultIntentForBlock(primary);
  const promptText = buildAiMissionPrompt(model, selectedIds, intentValue);
  const tokens = estimateTokens(promptText);
  const zoneObj = (model.zones || []).find((z) => z.id === primary.zone);

  const tagsHtml = (primary.tags || [])
    .map((t) => `<span class="tag">${esc(t)}</span>`)
    .join("");

  const filesHtml = (primary.files || []).length
    ? primary.files
        .map((f) => {
          const cls =
            f.lines > f.max_lines ? "over" : f.lines * 10 >= f.max_lines * 9 ? "warn" : "";
          const lock = f.is_facade ? "🔒 " : "";
          return `<div class="file-row">
            <span class="file-path" title="${esc(f.path)}">${lock}${esc(f.path)}</span>
            <span class="file-lines ${cls}">${f.lines}/${f.max_lines}</span>
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">Inga matchade filer på disk ännu.</p>`;

  const findingsHtml = (primary.findings || []).length
    ? primary.findings
        .map(
          (f) => `<div class="finding-card ${f.severity === "red" ? "red" : "yellow"}">
            <strong>${esc(f.rule)}</strong>: ${esc(f.message)}
          </div>`
        )
        .join("")
    : `<p class="panel-summary">Inga fynd i denna byggkloss.</p>`;

  const callersHtml = (primary.callers || []).length
    ? primary.callers
        .map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`)
        .join("")
    : `<span class="panel-summary">Inga direkta anropare</span>`;

  const depsHtml = (primary.dependencies || []).length
    ? primary.dependencies
        .map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`)
        .join("")
    : `<span class="panel-summary">Inga utgående beroenden</span>`;

  const symbols = primary.symbols || [];
  const extraSyms = symbols.length > 6 ? `<span class="tag">+${symbols.length - 6}</span>` : "";
  const symbolsHtml = symbols.slice(0, 6).map((s) => `<span class="tag">${esc(s)}</span>`).join("") + extraSyms;

  const flowsHtml = (primary.flows || []).length
    ? primary.flows.map((fl) => `<span class="tag">${esc(fl)}</span>`).join("")
    : "";

  const matrixHtml = (primary.matrix_checks || []).length
    ? primary.matrix_checks
        .map((mc) => {
          const hasTest = Boolean(mc.test);
          return `<div class="finding-card ${hasTest ? "green" : "yellow"}">
            <strong>${esc(mc.matrix_id)}[${esc(mc.cell)}]</strong>: ${esc(mc.expect)}
            ${hasTest ? `<span> · Test: <code>${esc(mc.test)}</code></span>` : " · Saknar test"}
          </div>`;
        })
        .join("")
    : "";

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">Nivå 3 · Klosskort · ${esc(zoneObj ? zoneObj.name : primary.zone)} (Lager ${primary.layer})</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(primary.id)}</h2>
        <span class="badge badge-health ${esc(primary.health)}">${statusLabel(primary.health, primary.status)}</span>
      </div>
      <p class="panel-summary">${esc(primary.summary)}</p>
      <div class="tag-row">
        ${primary.port_code ? `<span class="port-sample">${esc(primary.port_code)}</span>` : ""}
        ${tagsHtml}
        <span class="tag">Sprängradie: ${primary.impact_count}</span>
      </div>
    </div>

    <div class="section-block">
      <h3 class="section-title">Filer (${primary.file_count}) ${primary.facade ? `· Fasad 🔒 ${esc(primary.facade)}` : ""}</h3>
      <div class="file-list">${filesHtml}</div>
    </div>

    ${primary.findings.length > 0 ? `<div class="section-block"><h3 class="section-title">Fynd (${primary.findings.length})</h3><div class="findings-list">${findingsHtml}</div></div>` : ""}

    <div class="section-block">
      <h3 class="section-title">1-hopps ego-läge</h3>
      <div class="panel-summary">Anropas av (${primary.callers.length}):</div>
      <div class="chip-list">${callersHtml}</div>
      <div class="panel-summary">Pratar med (${primary.dependencies.length}):</div>
      <div class="chip-list">${depsHtml}</div>
    </div>

    ${flowsHtml ? `<div class="section-block"><h3 class="section-title">Flöden (${primary.flows.length})</h3><div class="tag-row">${flowsHtml}</div></div>` : ""}
    ${matrixHtml ? `<div class="section-block"><h3 class="section-title">Kantfall (${primary.matrix_checks.length})</h3>${matrixHtml}</div>` : ""}
    ${symbolsHtml ? `<div class="section-block"><h3 class="section-title">Symboler (${primary.symbols.length})</h3><div class="tag-row">${symbolsHtml}</div></div>` : ""}

    <div class="mission-box">
      <div class="panel-title-row">
        <h3 class="section-title">AI-uppdrag (~${tokens} tokens)</h3>
        <span class="panel-summary">${selectedIds.length > 1 ? `${selectedIds.length} valda` : "Shift+Klick: välj upp till 3"}</span>
      </div>
      <input id="mission-intent-input" class="mission-input" type="text" value="${esc(intentValue)}" aria-label="Avsikt för AI-uppdrag" />
      <pre id="mission-preview" class="mission-preview">${esc(promptText)}</pre>
      <button id="btn-copy-mission" type="button" class="primary-btn">Kopiera AI-uppdrag</button>
    </div>
  `;

  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });

  const intentInput = panelEl.querySelector("#mission-intent-input");
  const previewEl = panelEl.querySelector("#mission-preview");
  intentInput?.addEventListener("input", () => {
    const nextText = buildAiMissionPrompt(model, selectedIds, intentInput.value);
    if (previewEl) previewEl.textContent = nextText;
    handlers.onIntentChange(intentInput.value);
  });

  panelEl.querySelector("#btn-copy-mission")?.addEventListener("click", () => {
    const finalPrompt = buildAiMissionPrompt(model, selectedIds, intentInput ? intentInput.value : intentValue);
    handlers.onCopyMission(finalPrompt);
  });
}

export function renderSidePanel(panelEl, state, handlers) {
  if (!state.model) {
    panelEl.innerHTML = `<p class="panel-summary">Laddar arkitekturmodell…</p>`;
    return;
  }
  if (state.showDrift) {
    renderDriftPanel(panelEl, state.model, handlers);
    return;
  }
  if (state.selectedBlockIds.length > 0) {
    renderBlockPanel(panelEl, state.model, state.selectedBlockIds, state.customIntent, handlers);
    return;
  }
  renderOverviewPanel(panelEl, state.model, handlers);
}
