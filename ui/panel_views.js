import { esc, normalizeLang, statusGlyph, t } from "./i18n.js";

function proposalKindTag(prop, lang) {
  const isEn = normalizeLang(lang) === "en";
  const kind = prop?.payload?.kind || "";
  if (kind === "block_add") return isEn ? "New block" : "Ny kloss";
  if (kind === "drift_map") return isEn ? "Map file" : "Mappa fil";
  if (kind === "matrix_set") return isEn ? "Edge case" : "Kantfall";
  if (kind === "allow_duplicate") return isEn ? "Allow duplicate" : "Dubblett-undantag";
  if (kind === "learning_add") return isEn ? "Block learning" : "Kloss-lärdom";
  return kind;
}

function proposalSummaryText(prop, lang = "sv") {
  const isEn = normalizeLang(lang) === "en";
  const p = prop?.payload || {};
  if (p.kind === "block_add" && p.block) {
    const tail = p.block.summary ? ` — ${p.block.summary}` : "";
    return isEn
      ? `New block: ${p.block.id} in ${p.block.zone}${tail}`
      : `Ny kloss: ${p.block.id} i ${p.block.zone}${tail}`;
  }
  if (p.kind === "drift_map") {
    return isEn
      ? `Map file: ${p.path} -> ${p.block}`
      : `Mappa fil: ${p.path} -> ${p.block}`;
  }
  if (p.kind === "matrix_set") {
    const tail = p.expect ? ` — ${p.expect}` : "";
    return isEn
      ? `Edge case: ${p.matrix}[${p.cell}] (${p.owner})${tail}`
      : `Kantfall: ${p.matrix}[${p.cell}] (${p.owner})${tail}`;
  }
  if (p.kind === "allow_duplicate") {
    return isEn
      ? `Allow duplicate: ${p.symbol}`
      : `Undantag dubblett: ${p.symbol}`;
  }
  if (p.kind === "learning_add") {
    const doc = p.doc_path ? ` (${p.doc_path})` : "";
    return isEn
      ? `Learning for ${p.block}: ${p.rule}${doc}`
      : `Lärdom på ${p.block}: ${p.rule}${doc}`;
  }
  return p.kind || "";
}

function driftExcludeTarget(path) {
  const norm = String(path || "").replace(/\\/g, "/");
  const parts = norm.split("/");
  if (parts.length >= 3) {
    return { pattern: `${parts.slice(0, -1).join("/")}/**`, isDir: true };
  }
  return { pattern: norm, isDir: false };
}

export function renderDriftPanel(panelEl, model, lang, handlers) {
  const ro = Boolean(model.read_only);
  const disabledAttr = ro ? ` disabled title="${esc(t(lang, "action.readonly_hint"))}"` : "";
  const proposals = model.proposals || [];
  const unmapped = model.unmapped_files || [];
  const blocks = model.blocks || [];
  const blockOptions = blocks.length
    ? blocks.map((b) => `<option value="${esc(b.id)}">${esc(b.id)} (${esc(b.zone)})</option>`).join("")
    : `<option value="">${esc(t(lang, "drift.no_blocks"))}</option>`;

  const propHtml = proposals.length
    ? proposals
        .map((p) => {
          const kind = p.payload?.kind || "";
          const kindTag = proposalKindTag(p, lang);
          return `<div class="drift-card" data-prop-kind="${esc(kind)}">
            <div class="panel-title-row">
              <strong>${esc(p.id)}</strong>
              <div class="tag-row">
                ${kindTag ? `<span class="tag">${esc(kindTag)}</span>` : ""}
                ${p.author ? `<span class="tag">${esc(p.author)}</span>` : ""}
              </div>
            </div>
            <div class="file-row"><span class="file-path" style="white-space:normal;word-break:break-word;" title="${esc(proposalSummaryText(p, lang))}">${esc(proposalSummaryText(p, lang))}</span></div>
            ${p.reason ? `<p class="panel-summary">${esc(p.reason)}</p>` : ""}
            <div class="drift-controls">
              <button type="button" class="btn-approve-prop" data-prop-id="${esc(p.id)}"${disabledAttr}>${esc(t(lang, "drift.approve"))}</button>
              <button type="button" class="btn-reject-prop" data-prop-id="${esc(p.id)}"${disabledAttr}>${esc(t(lang, "drift.reject"))}</button>
            </div>
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "drift.proposals.empty"))}</p>`;

  const rows = unmapped.length
    ? unmapped
        .map(
          (f, idx) => {
            const excl = driftExcludeTarget(f.path);
            const exclLabel = t(lang, excl.isDir ? "exclude.drift_folder_btn" : "exclude.drift_file_btn");
            const exclTitle = ro ? t(lang, "action.readonly_hint") : t(lang, "exclude.drift_title", { pattern: excl.pattern });
            return `<div class="drift-card${f.rejected ? " is-rejected" : ""}">
            <div class="file-row">
              <span class="file-path" title="${esc(f.path)}">${esc(f.path)}</span>
              <span class="file-lines">${t(lang, "docs.lines", { n: f.lines })}</span>
            </div>
            ${f.rejected ? `<span class="badge badge-health red">${esc(t(lang, "drift.rejected_badge"))}</span>` : ""}
            <div class="drift-controls">
              <select class="drift-block-select" data-file-idx="${idx}"${ro || !blocks.length ? " disabled" : ""}>${blockOptions}</select>
              <button type="button" class="btn-approve-file" data-file-path="${esc(f.path)}" data-file-idx="${idx}"${ro || !blocks.length ? " disabled" : ""}>${esc(t(lang, "drift.approve"))}</button>
              <button type="button" class="btn-reject-file" data-file-path="${esc(f.path)}"${disabledAttr}>${esc(t(lang, "drift.reject"))}</button>
              <button type="button" class="ghost-btn btn-exclude-drift" data-exclude-pattern="${esc(excl.pattern)}"${ro ? " disabled" : ""} title="${esc(exclTitle)}">${esc(exclLabel)}</button>
            </div>
          </div>`;
          }
        )
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "drift.empty"))}</p>`;

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">${esc(t(lang, "drift.kicker"))}</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(t(lang, "drift.title", { n: proposals.length + unmapped.length }))}</h2>
        <button id="btn-close-drift" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
      <p class="panel-summary">${t(lang, "drift.desc")}</p>
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "drift.proposals", { n: proposals.length }))}</h3>
      ${propHtml}
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "drift.unmapped", { n: unmapped.length }))}</h3>
      ${rows}
    </div>
  `;
  panelEl.querySelector("#btn-close-drift")?.addEventListener("click", () => handlers.onCloseDrift());
  panelEl.querySelectorAll(".btn-approve-prop").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onApproveProposal(btn.getAttribute("data-prop-id")));
  });
  panelEl.querySelectorAll(".btn-reject-prop").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onRejectProposal(btn.getAttribute("data-prop-id")));
  });
  panelEl.querySelectorAll(".btn-approve-file").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = btn.getAttribute("data-file-idx");
      const sel = panelEl.querySelector(`.drift-block-select[data-file-idx="${idx}"]`);
      if (sel && sel.value) handlers.onApproveDriftFile(btn.getAttribute("data-file-path"), sel.value);
    });
  });
  panelEl.querySelectorAll(".btn-reject-file").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onRejectDriftFile(btn.getAttribute("data-file-path")));
  });
  panelEl.querySelectorAll(".btn-exclude-drift").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onAddExcludePath(btn.getAttribute("data-exclude-pattern")));
  });
}

export function renderDocsPanel(panelEl, model, selectedDocId, lang, handlers) {
  const docs = model.docs || [];
  const cards = docs.length
    ? docs
        .map((d) => {
          const isActive = d.id === selectedDocId;
          const missingBadge = !d.exists
            ? `<span class="badge badge-health red">${esc(t(lang, "docs.missing"))}</span>`
            : `<span class="tag">${esc(t(lang, "docs.lines", { n: d.lines }))}</span>`;
          const headings = (d.headings || []).length
            ? `<div class="doc-headings">${d.headings.slice(0, 8).map((h) => `<span class="tag">${esc(h)}</span>`).join("")}</div>`
            : "";
          const blockChips = (d.blocks || []).length
            ? `<div class="chip-list">${d.blocks
                .map((bid) => `<button type="button" class="link-chip" data-jump="${esc(bid)}">${esc(bid)}</button>`)
                .join("")}</div>`
            : "";
          return `<div class="doc-card${isActive ? " active" : ""}" data-doc-id="${esc(d.id)}">
            <div class="panel-title-row">
              <strong>${esc(d.title)}</strong>
              ${missingBadge}
            </div>
            <div class="file-row"><span class="file-path" title="${esc(d.path)}">${esc(d.path)}</span><span class="tag">${esc(d.id)}</span></div>
            <p class="panel-summary">${esc(d.summary)}</p>
            ${headings}
            ${blockChips}
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${t(lang, "docs.empty")}</p>`;

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">${esc(t(lang, "docs.kicker"))}</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(t(lang, "docs.title", { n: docs.length }))}</h2>
        <button id="btn-close-docs" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
      <p class="panel-summary">${t(lang, "docs.desc")}</p>
    </div>
    <div class="section-block">${cards}</div>
  `;
  panelEl.querySelector("#btn-close-docs")?.addEventListener("click", () => handlers.onCloseDocs());
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
}

export function renderGhostSummary(ghostDiff, lang) {
  if (!ghostDiff) return "";
  const added = (ghostDiff.blocks_added || []).length;
  const removed = (ghostDiff.blocks_removed || []).length;
  const changed = (ghostDiff.blocks_changed || []).length;
  const eAdd = (ghostDiff.edges_added || []).length;
  const eRem = (ghostDiff.edges_removed || []).length;
  const fAdd = ghostDiff.findings_added || [];
  const fRes = ghostDiff.findings_resolved || [];
  const sign = (n) => (n >= 0 ? `+${n}` : String(n));
  const emptyDiff = !added && !removed && !changed && !eAdd && !eRem && !fAdd.length && !fRes.length;
  const findingRows = fAdd.slice(0, 4).map((f) =>
    `<div class="finding-card ${f.severity === "red" ? "red" : "yellow"}">+ [${esc(f.rule)}] ${esc(f.path || f.block_id || "-")}</div>`
  ).join("");
  return `<div class="section-block ghost-panel-box">
    <h3 class="section-title">${esc(t(lang, "ghost.panel_title", { ref: ghostDiff.base_ref }))}</h3>
    ${emptyDiff
      ? `<p class="panel-summary">${esc(t(lang, "ghost.none", { ref: ghostDiff.base_ref }))}</p>`
      : `<div class="file-row"><span>${esc(t(lang, "ghost.files_delta", { n: ghostDiff.current_file_count, delta: sign(ghostDiff.file_delta) }))}</span><strong>${esc(t(lang, "ghost.red_delta", { delta: sign(ghostDiff.red_delta) }))}</strong></div>
         <div class="tag-row">
           <span class="tag">+${added} / −${removed} / Δ${changed}</span>
           <span class="tag">${esc(t(lang, "ghost.edges_summary", { added: eAdd, removed: eRem }))}</span>
           ${fRes.length ? `<span class="tag">${esc(t(lang, "ghost.resolved_badge", { n: fRes.length }))}</span>` : ""}
         </div>
         ${findingRows}`
    }
  </div>`;
}

export function openLegendModal({ actionBackdrop, actionModal, appState, onJumpBlock }) {
  if (!actionBackdrop || !actionModal) return;
  const lang = appState.lang;
  const model = appState.model;
  const zonesById = new Map((model?.zones || []).map((z) => [z.id, z.name]));
  const codedBlocks = (model?.blocks || [])
    .filter((b) => Boolean(b.port_code))
    .sort((a, b) => (b.callers?.length || 0) - (a.callers?.length || 0) || a.id.localeCompare(b.id));

  const legendItems = [
    ["sym-badge green", "✓", "legend.modal_ok_desc"],
    ["sym-badge yellow", "▲", "legend.modal_yellow_desc"],
    ["sym-badge red", "✕", "legend.modal_red_desc"],
    ["sym-badge rule", "↺", "legend.modal_cycle_desc"],
    ["sym-badge rule", "⊘", "legend.modal_dep_desc"],
    ["sym-badge rule", "↕", "legend.modal_lines_desc"],
    ["port-sample", "🔒", "legend.modal_facade_desc"],
  ]
    .map(([cls, glyph, key]) => `<div class="legend-modal-item"><span class="${cls}">${glyph}</span><span>${esc(t(lang, key))}</span></div>`)
    .join("");

  const heatLegendItems = [
    ["heat-swatch lvl-1", "", "legend.modal_heat_low"],
    ["heat-swatch lvl-2", "", "legend.modal_heat_med"],
    ["heat-swatch lvl-3", "", "legend.modal_heat_high"],
    ["heat-pill-sample", "3c", "legend.modal_heat_badge"],
    ["heat-coupling-sample", "⇄ 3c", "legend.modal_heat_coupling"],
  ]
    .map(([cls, glyph, key]) => `<div class="legend-modal-item"><span class="${cls}">${glyph}</span><span>${esc(t(lang, key))}</span></div>`)
    .join("");

  const codesHtml = codedBlocks.length
    ? codedBlocks
        .map((b) => {
          const zName = zonesById.get(b.zone) || b.zone;
          const hCls = b.health === "red" ? "red" : b.health === "yellow" ? "yellow" : "green";
          const callers = (b.callers || []).length;
          return `<button type="button" class="legend-code-btn" data-legend-jump="${esc(b.id)}">
            <span class="legend-code-left">
              <span class="port-sample">${esc(b.port_code)}</span>
              <span class="sym-badge ${hCls}">${statusGlyph(b.health, b.status)}</span>
              <span class="legend-code-id">${esc(b.id)}</span>
              <span class="panel-summary">· ${esc(zName)}</span>
            </span>
            <span class="tag">${esc(t(lang, "legend.modal_callers", { n: callers }))}</span>
          </button>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "legend.modal_codes_empty"))}</p>`;

  const closeLegend = () => {
    actionBackdrop.classList.add("hidden");
    actionModal.classList.remove("project-modal-wide");
    actionModal.innerHTML = "";
  };

  actionModal.classList.add("project-modal-wide");
  actionModal.innerHTML = `<div id="legend-help-modal" class="action-form">
    <div class="action-head">
      <h3>${esc(t(lang, "legend.modal_title"))}</h3>
      <button id="btn-legend-modal-close" type="button" class="ghost-btn">✕</button>
    </div>
    <div class="form-field">
      <span>${esc(t(lang, "legend.modal_status_head"))}</span>
      <div class="legend-modal-grid">${legendItems}</div>
    </div>
    <div class="form-field">
      <span>${esc(t(lang, "legend.modal_heat_head"))}</span>
      <div class="legend-modal-grid">${heatLegendItems}</div>
    </div>
    <div class="form-field">
      <span>${esc(t(lang, "legend.modal_codes_head", { n: codedBlocks.length }))}</span>
      <p class="panel-summary">${esc(t(lang, "legend.modal_codes_desc"))}</p>
      <div class="legend-codes-list">${codesHtml}</div>
    </div>
    <div class="action-foot">
      <button id="btn-legend-modal-done" type="button" class="primary-btn">${esc(t(lang, "legend.modal_close"))}</button>
    </div>
  </div>`;
  actionBackdrop.classList.remove("hidden");

  actionModal.querySelector("#btn-legend-modal-close")?.addEventListener("click", closeLegend);
  actionModal.querySelector("#btn-legend-modal-done")?.addEventListener("click", closeLegend);
  actionModal.querySelectorAll("[data-legend-jump]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.getAttribute("data-legend-jump");
      closeLegend();
      if (id && onJumpBlock) onJumpBlock(id);
    });
  });
}
