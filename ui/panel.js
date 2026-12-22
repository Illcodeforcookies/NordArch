import { renderCleanupPanel } from "./cleanup.js";
import { bindPanelLocationAndRefEvents, renderContractsTabHtml } from "./contracts.js";
import { renderEdgePanel } from "./edge_inspector.js";
import { renderTrendPanel } from "./export.js";
import { renderHeatPanel } from "./heat.js";
import { renderReviewPanel } from "./review.js";
import { renderHotspotsPanel } from "./hotspots.js";
import { esc, findingIcon, localizeFindingMsg, statusGlyph, t } from "./i18n.js";
import { renderDocsPanel, renderDriftPanel, renderGhostSummary } from "./panel_views.js";
import { buildAiMissionPrompt, defaultIntentForBlock, estimateTokens } from "./prompt.js";

function statusLabel(health, status, lang) {
  if (status === "planned") return t(lang, "status.planned");
  if (health === "red") return t(lang, "status.red");
  if (health === "yellow") return t(lang, "status.yellow");
  return t(lang, "status.green");
}

function extractCycleKey(msg) {
  return String(msg || "").replace(/^(?:Cirkelberoende|Dependency cycle):\s*/i, "").trim();
}

function renderCycleDismissBtn(finding, readOnly, lang) {
  if (finding?.rule !== "cycle") return "";
  const key = extractCycleKey(finding.message);
  if (!key) return "";
  const titleKey = readOnly ? "cycle.ignore_ro_title" : "cycle.ignore_title";
  return `<div class="finding-card-actions"><button type="button" class="ghost-btn finding-dismiss-btn" data-ignore-cycle="${esc(key)}"${readOnly ? " disabled" : ""} title="${esc(t(lang, titleKey))}">${esc(t(lang, "cycle.ignore_btn"))}</button></div>`;
}

function bindCycleRuleButtons(panelEl, handlers) {
  panelEl.querySelectorAll("[data-ignore-cycle]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onIgnoreCycle(btn.getAttribute("data-ignore-cycle")));
  });
  panelEl.querySelectorAll("[data-restore-cycle]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onRestoreCycle(btn.getAttribute("data-restore-cycle")));
  });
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
            ${renderCycleDismissBtn(f, Boolean(model.read_only), lang)}
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "overview.findings.empty"))}</p>`;

  const busBlocks = (model.blocks || [])
    .filter((b) => b.is_bus)
    .sort((a, b) => b.callers.length - a.callers.length || a.id.localeCompare(b.id));
  const busHtml = busBlocks.length
    ? busBlocks
        .map(
          (b) => `<button type="button" class="link-chip" data-jump="${esc(b.id)}">[${esc(b.port_code || "GP")}] ${esc(b.id)} (${b.callers.length})</button>`
        )
        .join("")
    : `<span class="panel-summary">${esc(t(lang, "overview.bus.empty"))}</span>`;

  const solutions = model.solutions || [];
  const solutionsHtml = solutions.length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "overview.solutions", { n: solutions.length }))}</h3>
        ${solutions
          .map((s) => {
            const projs = (s.projects || [])
              .map((p) => {
                const refs = (p.refs || []).length ? ` → ${p.refs.join(", ")}` : "";
                return `<div class="file-row"><span class="file-path" title="${esc(p.path)}">${esc(p.name)}${esc(refs)}</span></div>`;
              })
              .join("");
            return `<div class="finding-card green"><strong>${esc(s.name)}</strong> (${(s.projects || []).length})${projs}</div>`;
          })
          .join("")}
      </div>`
    : "";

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

  const ro = Boolean(model.read_only);
  const excludePaths = model.exclude_paths || [];
  const disAttr = ro ? ` disabled title="${esc(t(lang, "action.readonly_hint"))}"` : "";
  const excludeRows = excludePaths.length
    ? excludePaths
        .map((p) => `<div class="finding-card"><div class="file-row"><span class="file-path" title="${esc(p)}">${esc(p)}</span><button type="button" class="ghost-btn finding-dismiss-btn" data-remove-exclude="${esc(p)}"${disAttr}>${esc(t(lang, "exclude.remove_btn"))}</button></div></div>`)
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "exclude.empty"))}</p>`;
  const excludedHtml = `<div class="section-block">
    <h3 class="section-title">${esc(t(lang, "exclude.section", { n: excludePaths.length }))}</h3>
    <p class="panel-summary">${esc(t(lang, "exclude.hint"))}</p>
    <form id="exclude-add-form" class="exclude-form">
      <input id="exclude-path-input" type="text" class="drift-block-select" placeholder="${esc(t(lang, "exclude.input_ph"))}"${disAttr} />
      <button id="btn-exclude-add" type="submit" class="ghost-btn"${disAttr}>${esc(t(lang, "exclude.add_btn"))}</button>
    </form>
    <div id="exclude-form-error" class="finding-card red hidden"></div>
    ${excludeRows}
  </div>`;

  const ignoredCycles = model.ignored_cycles || [];
  const ignoredHtml = ignoredCycles.length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "cycle.ignored_section", { n: ignoredCycles.length }))}</h3>
        ${ignoredCycles
          .map(
            (cyc) => `<div class="finding-card">
              <div class="file-path">${esc(cyc)}</div>
              <div class="finding-card-actions">
                <button type="button" class="ghost-btn finding-dismiss-btn" data-restore-cycle="${esc(cyc)}"${ro ? " disabled" : ""}>${esc(t(lang, "cycle.restore_btn"))}</button>
              </div>
            </div>`
          )
          .join("")}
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
      <p class="panel-summary">${esc(t(lang, "overview.bus.hint"))}</p>
      <div class="chip-list">${busHtml}</div>
    </div>
    ${renderGhostSummary(ghostDiff, lang)}
    ${solutionsHtml}
    ${docsHtml}
    ${renderQuickActions(model, lang, "")}
    ${excludedHtml}
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "overview.findings", { n: (model.findings || []).length }))}</h3>
      ${problemHtml}
    </div>
    ${ignoredHtml}
  `;
  bindCycleRuleButtons(panelEl, handlers);
  bindQuickActions(panelEl, model, handlers);
  panelEl.querySelector("#exclude-add-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const inp = panelEl.querySelector("#exclude-path-input");
    const errEl = panelEl.querySelector("#exclude-form-error");
    const pattern = (inp?.value || "").trim();
    if (!pattern) return;
    errEl?.classList.add("hidden");
    const res = await handlers.onAddExcludePath(pattern);
    if (res && !res.ok && res.error && errEl) {
      errEl.textContent = res.error;
      errEl.classList.remove("hidden");
    }
  });
  panelEl.querySelectorAll("[data-remove-exclude]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onRemoveExcludePath(btn.getAttribute("data-remove-exclude")));
  });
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
            ${renderCycleDismissBtn(f, Boolean(model.read_only), lang)}
          </div>`
        )
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "block.findings.empty"))}</p>`;

  const cycleCutsHtml = (primary.cycle_cuts || []).length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "block.cycle_cut_title"))}</h3>
        ${primary.cycle_cuts
          .slice(0, 3)
          .map((adv) => {
            const c = adv.best_cut;
            return `<div class="finding-card yellow">
              <strong>✂ ${esc(t(lang, "block.cycle_cut_edge", { from: c.from, to: c.to, refs: c.ref_count }))}</strong>
              ${(c.sample_symbols || []).length ? `<div class="panel-summary">${esc(c.sample_symbols.join(", "))}</div>` : ""}
            </div>`;
          })
          .join("")}
      </div>`
    : "";

  const testsHtml = (primary.tests || []).length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "block.tests", { n: primary.tests.length }))}</h3>
        <div class="file-list">${primary.tests
          .slice(0, 8)
          .map(
            (tl) => `<div class="file-row">
              <span class="file-path" title="${esc(tl.path)}">${esc(tl.path)}</span>
              <span class="file-actions">
                <span class="tag">${esc(t(lang, `test.match.${tl.match_kind}`))}</span>
                <button type="button" class="loc-open-btn btn-copy-loc" data-copy-path="${esc(tl.path)}" data-copy-line="1" title="${esc(t(lang, "loc.copy_title"))}">📋</button>
                <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(tl.path)}" data-open-line="1" title="${esc(t(lang, "loc.open_title"))}">↗</button>
              </span>
            </div>`
          )
          .join("")}</div>
      </div>`
    : "";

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

  const blockLearnings = primary.learnings || [];
  const learningsHtml = blockLearnings.length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "block.learnings", { n: blockLearnings.length }))}</h3>
        ${blockLearnings.map((item) => `<div class="finding-card green">📌 ${esc(item)}</div>`).join("")}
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
    ${cycleCutsHtml}
    ${testsHtml}
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "block.ego"))}</h3>
      <div class="panel-summary">${esc(t(lang, "block.callers", { n: primary.callers.length }))}</div>
      <div class="chip-list">${callersHtml}</div>
      <div class="panel-summary">${esc(t(lang, "block.deps", { n: primary.dependencies.length }))}</div>
      <div class="chip-list">${depsHtml}</div>
    </div>
    ${blockDocsHtml}
    ${learningsHtml}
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

  bindCycleRuleButtons(panelEl, handlers);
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
    : state.showTrend
      ? `trend:${state.trendState?.loading ? "1" : "0"}:${state.trendState?.report?.points?.length || 0}`
      : state.showCleanup
        ? `cleanup:${state.cleanupState?.loading ? "1" : "0"}:${state.cleanupState?.report?.unused_file_count || 0}:${state.cleanupState?.report?.unused_symbol_count || 0}:${state.cleanupState?.report?.deprecated_block_count || 0}:${state.cleanupState?.report?.allowed_unused?.length || 0}`
        : state.showHeat
          ? `heat:${state.heatDays}:${state.heatState?.loading ? "1" : "0"}:${state.heatState?.available ? "1" : "0"}:${state.heatState?.report?.hidden_couplings?.length || 0}:${state.selectedHeatPair?.block_a || ""}:${state.selectedHeatPair?.block_b || ""}`
        : state.showReview
          ? `review:${state.reviewBaseRef || state.reviewState?.baseRef || ""}:${state.reviewState?.loading ? "1" : "0"}:${state.reviewState?.available ? "1" : "0"}:${state.reviewState?.reasonCode || ""}:${state.reviewState?.report?.verdict || ""}:${state.reviewState?.report?.contract_changes?.length || 0}:${state.reviewState?.report?.new_red_count || 0}:${state.reviewState?.report?.new_yellow_count || 0}:${state.reviewState?.report?.diff?.edges_added?.length || 0}`
        : state.showHotspots
          ? `hotspots:${lang}:${state.hotspotsDays}:${state.hotspotsState?.loading ? "1" : "0"}:${state.hotspotsState?.error ? "err" : "ok"}:${state.hotspotsState?.report?.project || ""}:${state.hotspotsState?.report?.window_days || ""}:${state.hotspotsState?.report?.analyzed_commits || 0}:${state.hotspotsState?.report?.scoring_mode || ""}:${state.hotspotsState?.report?.blocks?.length || 0}`
        : state.showDrift
        ? "drift"
        : state.showDocs
          ? `docs:${state.selectedDocId || ""}`
          : state.selectedEdge
            ? `edge:${state.selectedEdge.from}->${state.selectedEdge.to}:${state.edgeState?.loading ? "1" : "0"}:${state.edgeState?.report?.file_link_count || 0}`
            : state.selectedBlockIds.length > 0
            ? `block:${state.selectedBlockIds.join(",")}:${state.blockTab || "overview"}`
            : `overview:${state.showGhost ? (state.ghostDiff?.base_ref || "on") : "off"}`;
  const viewChanged = panelEl.dataset.viewKey !== viewKey;
  panelEl.dataset.viewKey = viewKey;

  if (!state.model) {
    panelEl.innerHTML = `<p class="panel-summary">${esc(t(lang, "panel.loading"))}</p>`;
    return;
  }
  if (state.showTrend) {
    renderTrendPanel(panelEl, state.trendState || {}, lang, handlers);
  } else if (state.showCleanup) {
    renderCleanupPanel(panelEl, state.cleanupState || {}, state.model, lang, handlers, state.cleanupFilter || "");
  } else if (state.showHeat) {
    renderHeatPanel(panelEl, state, handlers);
  } else if (state.showReview) {
    renderReviewPanel(panelEl, state, handlers);
  } else if (state.showHotspots) {
    renderHotspotsPanel(panelEl, state, handlers);
  } else if (state.showDrift) {
    renderDriftPanel(panelEl, state.model, lang, handlers);
  } else if (state.showDocs) {
    renderDocsPanel(panelEl, state.model, state.selectedDocId, lang, handlers);
  } else if (state.selectedEdge) {
    renderEdgePanel(panelEl, state.selectedEdge, state.edgeState || {}, lang, handlers);
  } else if (state.selectedBlockIds.length > 0) {
    renderBlockPanel(panelEl, state, handlers);
  } else {
    renderOverviewPanel(panelEl, state.model, lang, handlers, state.showGhost ? state.ghostDiff : null);
  }
  if (viewChanged) {
    panelEl.scrollTop = 0;
  }
}
