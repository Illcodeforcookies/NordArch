import { esc, normalizeLang, t } from "./i18n.js";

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
          (f, idx) => `<div class="drift-card${f.rejected ? " is-rejected" : ""}">
            <div class="file-row">
              <span class="file-path" title="${esc(f.path)}">${esc(f.path)}</span>
              <span class="file-lines">${t(lang, "docs.lines", { n: f.lines })}</span>
            </div>
            ${f.rejected ? `<span class="badge badge-health red">${esc(t(lang, "drift.rejected_badge"))}</span>` : ""}
            <div class="drift-controls">
              <select class="drift-block-select" data-file-idx="${idx}"${ro || !blocks.length ? " disabled" : ""}>${blockOptions}</select>
              <button type="button" class="btn-approve-file" data-file-path="${esc(f.path)}" data-file-idx="${idx}"${ro || !blocks.length ? " disabled" : ""}>${esc(t(lang, "drift.approve"))}</button>
              <button type="button" class="btn-reject-file" data-file-path="${esc(f.path)}"${disabledAttr}>${esc(t(lang, "drift.reject"))}</button>
            </div>
          </div>`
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
