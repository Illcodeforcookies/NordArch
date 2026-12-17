import { bindPanelLocationAndRefEvents, renderContractsTabHtml } from "./contracts.js";
import { esc, findingIcon, localizeFindingMsg, statusGlyph, t } from "./i18n.js";
import { buildAiMissionPrompt, defaultIntentForBlock, estimateTokens } from "./prompt.js";

function statusLabel(health, status, lang) {
  if (status === "planned") return t(lang, "status.planned");
  if (health === "red") return t(lang, "status.red");
  if (health === "yellow") return t(lang, "status.yellow");
  return t(lang, "status.green");
}

function renderQuickActions(model, lang, blockId) {
  const ro = Boolean(model.read_only);
  const disabledAttr = ro ? ` disabled title="${esc(t(lang, "action.readonly_hint"))}"` : "";
  const driftCount = (model.unmapped_files || []).length + (model.proposals || []).length;
  return `<div class="section-block quick-actions">
    <h3 class="section-title">${esc(t(lang, "actions.title"))}</h3>
    <div class="action-btn-list">
      <button id="btn-action-new-block" type="button" class="action-btn" data-block="${esc(blockId || "")}"${disabledAttr}>${esc(t(lang, "actions.new_block"))}</button>
      <button id="btn-action-new-matrix" type="button" class="action-btn" data-block="${esc(blockId || "")}"${disabledAttr}>${esc(t(lang, "actions.new_matrix"))}</button>
      <button id="btn-action-drift" type="button" class="action-btn" ${disabledAttr}>${esc(t(lang, "actions.drift", { n: driftCount }))}</button>
    </div>
  </div>`;
}

function bindQuickActions(panelEl, model, handlers) {
  const blockObj = (model.blocks || []).find((b) => b.id === panelEl.querySelector("#btn-action-new-block")?.getAttribute("data-block"));
  panelEl.querySelector("#btn-action-new-block")?.addEventListener("click", () => {
    handlers.onOpenNewBlock(blockObj?.zone || "");
  });
  panelEl.querySelector("#btn-action-new-matrix")?.addEventListener("click", () => {
    handlers.onOpenNewMatrix(blockObj?.id || "");
  });
  panelEl.querySelector("#btn-action-drift")?.addEventListener("click", () => {
    handlers.onOpenDrift();
  });
}

function proposalSummaryText(prop) {
  const p = prop.payload || {};
  if (p.kind === "block_add" && p.block) return `block_add: ${p.block.id} (${p.block.zone})`;
  if (p.kind === "drift_map") return `drift_map: ${p.path} -> ${p.block}`;
  if (p.kind === "matrix_set") return `matrix_set: ${p.matrix}[${p.cell}] (${p.owner})`;
  return p.kind || "";
}

function renderDriftPanel(panelEl, model, lang, handlers) {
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
        .map(
          (p) => `<div class="drift-card">
            <div class="panel-title-row">
              <strong>${esc(p.id)}</strong>
              ${p.author ? `<span class="tag">${esc(p.author)}</span>` : ""}
            </div>
            <div class="file-row"><span class="file-path">${esc(proposalSummaryText(p))}</span></div>
            ${p.reason ? `<p class="panel-summary">${esc(p.reason)}</p>` : ""}
            <div class="drift-controls">
              <button type="button" class="btn-approve-prop" data-prop-id="${esc(p.id)}"${disabledAttr}>${esc(t(lang, "drift.approve"))}</button>
              <button type="button" class="btn-reject-prop" data-prop-id="${esc(p.id)}"${disabledAttr}>${esc(t(lang, "drift.reject"))}</button>
            </div>
          </div>`
        )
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

function renderDocsPanel(panelEl, model, selectedDocId, lang, handlers) {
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

function renderGhostSummary(ghostDiff, lang) {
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

function renderOverviewPanel(panelEl, model, lang, handlers, ghostDiff = null) {
  const topProblems = (model.findings || []).slice(0, 6);
  const problemHtml = topProblems.length
    ? topProblems
        .map((f) => {
          const where = f.path || f.block_id;
          const loc = where ? `<span class="tag">${esc(where)}</span> ` : "";
          const msg = localizeFindingMsg(f.rule, f.message, lang);
          return `<div class="finding-card ${f.severity === "red" ? "red" : "yellow"}">
            ${loc}<strong>${esc(findingIcon(f.rule))} ${esc(f.rule)}</strong>: ${esc(msg)}
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "overview.findings.empty"))}</p>`;

  const busBlocks = (model.blocks || [])
    .filter((b) => b.is_bus)
    .sort((a, b) => b.callers.length - a.callers.length || a.id.localeCompare(b.id));
  const shownBus = busBlocks.slice(0, 8);
  const extraBus = busBlocks.length > 8 ? `<span class="tag">${esc(t(lang, "overview.bus.more", { n: busBlocks.length - 8 }))}</span>` : "";
  const busHtml = shownBus.length
    ? shownBus
        .map(
          (b) => `<button type="button" class="link-chip" data-jump="${esc(b.id)}">[${esc(b.port_code || "GP")}] ${esc(b.id)} (${b.callers.length})</button>`
        )
        .join("") + extraBus
    : `<span class="panel-summary">${esc(t(lang, "overview.bus.empty"))}</span>`;

  const docs = model.docs || [];
  const docsHtml = docs.length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "overview.docs", { n: docs.length }))}</h3>
        <div class="chip-list">${docs
          .slice(0, 6)
          .map((d) => `<button type="button" class="link-chip" data-open-doc="${esc(d.id)}">${esc(d.title)}</button>`)
          .join("")}</div>
      </div>`
    : "";

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">${esc(t(lang, "overview.kicker"))}</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(model.project)}</h2>
        <span class="badge badge-health ${model.red_count > 0 ? "red" : model.yellow_count > 0 ? "yellow" : "green"}">
          ${esc(t(lang, "overview.counts", { r: model.red_count, y: model.yellow_count }))}
        </span>
      </div>
      <p class="panel-summary">${t(lang, "overview.tip")}</p>
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "overview.metrics"))}</h3>
      <div class="file-row"><span>${esc(t(lang, "overview.m.zones"))}</span><strong>${model.zones.length}</strong></div>
      <div class="file-row"><span>${esc(t(lang, "overview.m.blocks"))}</span><strong>${model.block_count}</strong></div>
      <div class="file-row"><span>${esc(t(lang, "overview.m.files"))}</span><strong>${model.file_count}</strong></div>
      <div class="file-row"><span>${esc(t(lang, "overview.m.docs"))}</span><strong>${docs.length}</strong></div>
      <div class="file-row"><span>${esc(t(lang, "overview.m.detours"))}</span><strong>${model.redundant_edge_count}</strong></div>
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "overview.bus"))}</h3>
      <div class="chip-list">${busHtml}</div>
    </div>
    ${renderGhostSummary(ghostDiff, lang)}
    ${docsHtml}
    ${renderQuickActions(model, lang, "")}
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "overview.findings", { n: (model.findings || []).length }))}</h3>
      ${problemHtml}
    </div>
  `;
  bindQuickActions(panelEl, model, handlers);
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
  panelEl.querySelectorAll("[data-open-doc]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onOpenDoc(btn.getAttribute("data-open-doc")));
  });
}

function bindContractsFilter(panelEl, primary, contractsBundle, state, lang, handlers) {
  const inputEl = panelEl.querySelector("#contracts-filter-input");
  inputEl?.addEventListener("input", () => {
    const val = inputEl.value;
    const caret = inputEl.selectionStart ?? val.length;
    handlers.onContractsFilterChange(val);
    const bodyEl = panelEl.querySelector("#contracts-tab-body");
    if (!bodyEl) return;
    bodyEl.innerHTML = renderContractsTabHtml(
      primary,
      contractsBundle,
      val,
      state.contractsLoading,
      state.contractsError,
      lang,
      { expandedRefKey: state.expandedRefKey, refsCache: state.refsCache, refsLoading: state.refsLoading }
    );
    const nextInput = panelEl.querySelector("#contracts-filter-input");
    if (nextInput) {
      nextInput.focus();
      nextInput.setSelectionRange(caret, caret);
      bindContractsFilter(panelEl, primary, contractsBundle, state, lang, handlers);
      bindPanelLocationAndRefEvents(bodyEl, handlers);
      bodyEl.querySelectorAll("[data-jump]").forEach((btn) => {
        btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
      });
    }
  });
}

function renderBlockPanel(panelEl, state, handlers) {
  const model = state.model;
  const selectedIds = state.selectedBlockIds || [];
  const customIntent = state.customIntent;
  const lang = state.lang || "sv";
  const blocksById = new Map((model.blocks || []).map((b) => [b.id, b]));
  const primary = blocksById.get(selectedIds[0]);
  if (!primary) {
    renderOverviewPanel(panelEl, model, lang, handlers);
    return;
  }

  const contractsEntry = state.contractsCache?.[primary.id] || null;
  const contractsBundle = contractsEntry?.bundle || null;
  const includeNeighbors = Boolean(state.includeNeighborContracts);
  const blockTab = state.blockTab === "contracts" ? "contracts" : "overview";
  const intentValue = customIntent !== null ? customIntent : defaultIntentForBlock(primary, lang);
  const promptOpts = { includeNeighborContracts: includeNeighbors, contractsBundle };
  const promptText = buildAiMissionPrompt(model, selectedIds, intentValue, lang, promptOpts);
  const tokens = estimateTokens(promptText);
  const zoneObj = (model.zones || []).find((z) => z.id === primary.zone);

  const tagsHtml = (primary.tags || []).map((tg) => `<span class="tag">${esc(tg)}</span>`).join("");

  const filesHtml = (primary.files || []).length
    ? primary.files
        .map((f) => {
          const cls = f.lines > f.max_lines ? "over" : f.lines * 10 >= f.max_lines * 9 ? "warn" : "";
          const lock = f.is_facade ? "🔒 " : "";
          return `<div class="file-row">
            <span class="file-path" title="${esc(f.path)}">${lock}${esc(f.path)}</span>
            <span class="file-actions">
              <span class="file-lines ${cls}">${f.lines}/${f.max_lines}</span>
              <button type="button" class="loc-open-btn btn-copy-loc" data-copy-path="${esc(f.path)}" data-copy-line="1" title="${esc(t(lang, "loc.copy_title"))}">📋</button>
              <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(f.path)}" data-open-line="1" title="${esc(t(lang, "loc.open_title"))}">↗</button>
            </span>
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "block.files.empty"))}</p>`;

  const findingsHtml = (primary.findings || []).length
    ? primary.findings
        .map(
          (f) => `<div class="finding-card ${f.severity === "red" ? "red" : "yellow"}">
            <strong>${esc(findingIcon(f.rule))} ${esc(f.rule)}</strong>: ${esc(localizeFindingMsg(f.rule, f.message, lang))}
          </div>`
        )
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "block.findings.empty"))}</p>`;

  const callersHtml = (primary.callers || []).length
    ? primary.callers.map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`).join("")
    : `<span class="panel-summary">${esc(t(lang, "block.callers.empty"))}</span>`;

  const depsHtml = (primary.dependencies || []).length
    ? primary.dependencies.map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`).join("")
    : `<span class="panel-summary">${esc(t(lang, "block.deps.empty"))}</span>`;

  const docsById = new Map((model.docs || []).map((d) => [d.id, d]));
  const linkedDocs = (primary.docs || []).map((id) => docsById.get(id)).filter(Boolean);
  const blockDocsHtml = linkedDocs.length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "block.docs", { n: linkedDocs.length }))}</h3>
        <div class="chip-list">${linkedDocs
          .map((d) => `<button type="button" class="link-chip" data-open-doc="${esc(d.id)}" title="${esc(d.path)}">${esc(d.title)}${d.exists ? "" : " ⚠"}</button>`)
          .join("")}</div>
      </div>`
    : "";

  const symbols = primary.symbols || [];
  const extraSyms = symbols.length > 6 ? `<span class="tag">+${symbols.length - 6}</span>` : "";
  const symbolsHtml = symbols.slice(0, 6).map((s) => `<span class="tag">${esc(s)}</span>`).join("") + extraSyms;
  const flowsHtml = (primary.flows || []).map((fl) => `<span class="tag">${esc(fl)}</span>`).join("");
  const matrixHtml = (primary.matrix_checks || [])
    .map((mc) => {
      const hasTest = Boolean(mc.test);
      return `<div class="finding-card ${hasTest ? "green" : "yellow"}">
        <strong>${esc(mc.matrix_id)}[${esc(mc.cell)}]</strong>: ${esc(mc.expect)}
        ${hasTest ? `<span> · Test: <code>${esc(mc.test)}</code></span>` : ` · ${esc(t(lang, "block.matrix.missing"))}`}
      </div>`;
    })
    .join("");

  const zoneTitle = zoneObj ? zoneObj.name : primary.zone;
  const facadeTxt = primary.facade ? ` · ${t(lang, "block.facade", { path: primary.facade })}` : "";
  const contractCount = contractsBundle?.block?.contract_count ?? primary.contract_count ?? 0;

  const tabsHtml = `<div class="segmented panel-tabs" role="tablist">
    <button id="tab-block-overview" type="button" class="seg-btn${blockTab === "overview" ? " active" : ""}">${esc(t(lang, "block.tab.overview"))}</button>
    <button id="tab-block-contracts" type="button" class="seg-btn${blockTab === "contracts" ? " active" : ""}">${esc(t(lang, "block.tab.contracts", { n: contractCount }))}</button>
  </div>`;

  const bodyHtml = blockTab === "contracts"
    ? `<div id="contracts-tab-body">${renderContractsTabHtml(primary, contractsBundle, state.contractsFilter, state.contractsLoading, state.contractsError, lang, { expandedRefKey: state.expandedRefKey, refsCache: state.refsCache, refsLoading: state.refsLoading })}</div>`
    : `<div class="section-block">
      <h3 class="section-title">${esc(t(lang, "block.files", { n: primary.file_count }))}${esc(facadeTxt)}</h3>
      <div class="file-list">${filesHtml}</div>
    </div>
    ${primary.findings.length > 0 ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "block.findings", { n: primary.findings.length }))}</h3><div class="findings-list">${findingsHtml}</div></div>` : ""}
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "block.ego"))}</h3>
      <div class="panel-summary">${esc(t(lang, "block.callers", { n: primary.callers.length }))}</div>
      <div class="chip-list">${callersHtml}</div>
      <div class="panel-summary">${esc(t(lang, "block.deps", { n: primary.dependencies.length }))}</div>
      <div class="chip-list">${depsHtml}</div>
    </div>
    ${blockDocsHtml}
    ${flowsHtml ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "block.flows", { n: primary.flows.length }))}</h3><div class="tag-row">${flowsHtml}</div></div>` : ""}
    ${matrixHtml ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "block.matrix", { n: primary.matrix_checks.length }))}</h3>${matrixHtml}</div>` : ""}
    ${symbolsHtml ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "block.symbols", { n: primary.symbols.length }))}</h3><div class="tag-row">${symbolsHtml}</div></div>` : ""}
    ${renderQuickActions(model, lang, primary.id)}
    <div class="mission-box">
      <div class="panel-title-row">
        <h3 id="mission-title" class="section-title">${esc(t(lang, "mission.title", { n: tokens }))}</h3>
        <span class="panel-summary">${esc(selectedIds.length > 1 ? t(lang, "mission.multi", { n: selectedIds.length }) : t(lang, "mission.hint"))}</span>
      </div>
      <label class="mission-checkbox-row">
        <input id="mission-include-neighbors" type="checkbox"${includeNeighbors ? " checked" : ""} />
        <span>${esc(t(lang, "mission.include_neighbors"))}</span>
      </label>
      <input id="mission-intent-input" class="mission-input" type="text" value="${esc(intentValue)}" aria-label="AI mission intent" />
      <pre id="mission-preview" class="mission-preview">${esc(promptText)}</pre>
      <button id="btn-copy-mission" type="button" class="primary-btn">${esc(t(lang, "mission.copy"))}</button>
    </div>`;

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">${esc(t(lang, "block.kicker", { zone: zoneTitle, layer: primary.layer }))}</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(primary.id)}</h2>
        <span class="badge badge-health ${esc(primary.health)}">${esc(statusGlyph(primary.health, primary.status))} ${esc(statusLabel(primary.health, primary.status, lang))}</span>
      </div>
      <p class="panel-summary">${esc(primary.summary)}</p>
      <div class="tag-row">
        ${primary.port_code ? `<span class="port-sample">${esc(primary.port_code)}</span>` : ""}
        ${tagsHtml}
        <span class="tag">${esc(t(lang, "block.impact", { n: primary.impact_count }))}</span>
      </div>
    </div>
    ${tabsHtml}
    ${bodyHtml}
  `;

  panelEl.querySelector("#tab-block-overview")?.addEventListener("click", () => handlers.onBlockTabChange("overview"));
  panelEl.querySelector("#tab-block-contracts")?.addEventListener("click", () => handlers.onBlockTabChange("contracts"));
  bindContractsFilter(panelEl, primary, contractsBundle, state, lang, handlers);
  bindPanelLocationAndRefEvents(panelEl, handlers);

  bindQuickActions(panelEl, model, handlers);
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
  panelEl.querySelectorAll("[data-open-doc]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onOpenDoc(btn.getAttribute("data-open-doc")));
  });

  const neighborCb = panelEl.querySelector("#mission-include-neighbors");
  neighborCb?.addEventListener("change", () => {
    handlers.onToggleNeighborContracts(Boolean(neighborCb.checked));
  });

  const intentInput = panelEl.querySelector("#mission-intent-input");
  const previewEl = panelEl.querySelector("#mission-preview");
  const titleEl = panelEl.querySelector("#mission-title");
  intentInput?.addEventListener("input", () => {
    const nextText = buildAiMissionPrompt(model, selectedIds, intentInput.value, lang, promptOpts);
    if (previewEl) previewEl.textContent = nextText;
    if (titleEl) titleEl.textContent = t(lang, "mission.title", { n: estimateTokens(nextText) });
    handlers.onIntentChange(intentInput.value);
  });
  panelEl.querySelector("#btn-copy-mission")?.addEventListener("click", () => {
    const finalPrompt = buildAiMissionPrompt(
      model,
      selectedIds,
      intentInput ? intentInput.value : intentValue,
      lang,
      promptOpts
    );
    handlers.onCopyMission(finalPrompt);
  });
}

export function renderSidePanel(panelEl, state, handlers) {
  const lang = state.lang || "sv";
  const viewKey = !state.model
    ? "loading"
    : state.showDrift
      ? "drift"
      : state.showDocs
        ? `docs:${state.selectedDocId || ""}`
        : state.selectedBlockIds.length > 0
          ? `block:${state.selectedBlockIds.join(",")}:${state.blockTab || "overview"}`
          : `overview:${state.showGhost ? (state.ghostDiff?.base_ref || "on") : "off"}`;
  const viewChanged = panelEl.dataset.viewKey !== viewKey;
  panelEl.dataset.viewKey = viewKey;

  if (!state.model) {
    panelEl.innerHTML = `<p class="panel-summary">${esc(t(lang, "panel.loading"))}</p>`;
    return;
  }
  if (state.showDrift) {
    renderDriftPanel(panelEl, state.model, lang, handlers);
  } else if (state.showDocs) {
    renderDocsPanel(panelEl, state.model, state.selectedDocId, lang, handlers);
  } else if (state.selectedBlockIds.length > 0) {
    renderBlockPanel(panelEl, state, handlers);
  } else {
    renderOverviewPanel(panelEl, state.model, lang, handlers, state.showGhost ? state.ghostDiff : null);
  }
  if (viewChanged) {
    panelEl.scrollTop = 0;
  }
}
