import { esc, findingIcon, localizeFindingMsg, t } from "./i18n.js";
import { renderGhostSummary } from "./panel_views.js";

function extractCycleKey(msg) {
  return String(msg || "").replace(/^(?:Cirkelberoende|Dependency cycle):\s*/i, "").trim();
}

export function renderCycleDismissBtn(finding, readOnly, lang) {
  if (finding?.rule !== "cycle") return "";
  const key = extractCycleKey(finding.message);
  if (!key) return "";
  const titleKey = readOnly ? "cycle.ignore_ro_title" : "cycle.ignore_title";
  return `<div class="finding-card-actions"><button type="button" class="ghost-btn finding-dismiss-btn" data-ignore-cycle="${esc(key)}"${readOnly ? " disabled" : ""} title="${esc(t(lang, titleKey))}">${esc(t(lang, "cycle.ignore_btn"))}</button></div>`;
}

export function bindCycleRuleButtons(panelEl, handlers) {
  panelEl.querySelectorAll("[data-ignore-cycle]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onIgnoreCycle(btn.getAttribute("data-ignore-cycle")));
  });
  panelEl.querySelectorAll("[data-restore-cycle]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onRestoreCycle(btn.getAttribute("data-restore-cycle")));
  });
}

export function renderQuickActions(model, lang, blockId) {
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

export function bindQuickActions(panelEl, model, handlers) {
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

export function renderOverviewPanel(panelEl, model, lang, handlers, ghostDiff = null) {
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
