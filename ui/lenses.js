import { buildActiveFlowOverlay } from "./canvas_flows.js";
import { esc, statusGlyph, t } from "./i18n.js";
import { updateCalmTopbarControls } from "./v2_panels.js";

function buildHealthMap(model) {
  const map = new Map();
  for (const b of model?.blocks || []) map.set(b.id, b.health || "green");
  return map;
}

function renderFlowsLens(container, model, lang, onlyProblems, handlers) {
  const flows = model?.flows || [];
  if (!flows.length) {
    container.innerHTML = `<div class="lens-empty"><h2>${esc(t(lang, "flow.title", { n: 0 }))}</h2><p>${esc(t(lang, "flow.empty"))}</p></div>`;
    return;
  }
  const healthMap = buildHealthMap(model);
  const cards = flows
    .map((fl) => {
      const stepsSum = fl.steps.reduce((acc, s) => acc + (s.budget_ms || 0), 0);
      const maxScale = Math.max(fl.budget_ms || 1, stepsSum || 1);
      const over = stepsSum > fl.budget_ms;
      const limitPct = Math.min(100, Math.round((fl.budget_ms / maxScale) * 100));
      const lineLeft = limitPct >= 100 ? "calc(100% - 2px)" : `${limitPct}%`;
      const anyStepIssue = fl.steps.some((s) => (healthMap.get(s.block) || "yellow") !== "green");
      if (onlyProblems && !over && !anyStepIssue) return "";

      const rows = fl.steps
        .map((st, idx) => {
          const h = healthMap.get(st.block) || "yellow";
          const pct = Math.max(4, Math.min(100, Math.round((st.budget_ms / maxScale) * 100)));
          return `<div class="flow-step-row" data-block="${esc(st.block)}">
            <div class="flow-step-meta">
              <span class="sym-badge ${esc(h)}">${h === "red" ? "✕" : h === "yellow" ? "▲" : "✓"}</span>
              <strong>${idx + 1}. ${esc(st.block)}</strong>
              <span class="panel-summary">${esc(st.action)}</span>
            </div>
            <div class="flow-bar-track">
              <div class="flow-bar-fill ${esc(h)}" style="width: ${pct}%"></div>
              <div class="flow-budget-line" style="left: ${lineLeft}"></div>
            </div>
            <div class="flow-step-right">
              <span class="tag">${st.budget_ms} ms</span>
              <button type="button" class="link-chip btn-lens-map" data-block="${esc(st.block)}">${esc(t(lang, "flow.show_map"))}</button>
            </div>
          </div>`;
        })
        .join("");

      return `<article class="lens-card${over ? " over-budget" : ""}">
        <div class="lens-card-head">
          <div>
            <h3>${esc(fl.name)} <span class="tag">${esc(fl.id)}</span></h3>
            <p class="panel-summary">${esc(t(lang, "flow.trigger", { trigger: fl.trigger }))}</p>
          </div>
          <div class="flow-card-actions">
            <button type="button" class="link-chip btn-flow-map" data-flow-id="${esc(fl.id)}">${esc(t(lang, "flow.show_flow_map"))}</button>
            <span class="badge badge-health ${over ? "red" : "green"}">${esc(t(lang, "flow.budget", { sum: stepsSum, max: fl.budget_ms }))} · ${esc(t(lang, over ? "flow.over" : "flow.ok"))}</span>
          </div>
        </div>
        <div class="flow-steps-list">${rows}</div>
      </article>`;
    })
    .filter(Boolean)
    .join("");

  container.innerHTML = `<div class="lens-wrap">
    <div class="lens-header">
      <div><h2>${esc(t(lang, "flow.title", { n: flows.length }))}</h2><p class="panel-summary">${esc(t(lang, "flow.subtitle"))}</p></div>
    </div>
    <div class="lens-stack">${cards || `<p class="panel-summary">${esc(t(lang, onlyProblems ? "flow.empty_filtered" : "flow.empty"))}</p>`}</div>
  </div>`;

  container.querySelectorAll(".flow-step-row").forEach((row) => {
    row.addEventListener("click", (ev) => {
      if (ev.target.closest(".btn-lens-map")) return;
      handlers.onSelectBlock(row.getAttribute("data-block"));
    });
  });
  container.querySelectorAll(".btn-lens-map").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onShowOnMap(btn.getAttribute("data-block")));
  });
  container.querySelectorAll(".btn-flow-map").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onShowFlowOnMap?.(btn.getAttribute("data-flow-id")));
  });
}

function classifyCell(cell) {
  if (!cell || !cell.expect || !cell.expect.trim()) return "red";
  if (!cell.test || !cell.test.trim()) return "yellow";
  return "green";
}

function renderMatrixLens(container, appState, handlers) {
  const model = appState.model;
  const lang = appState.lang;
  const mats = model?.matrices || [];
  if (!mats.length) {
    container.innerHTML = `<div class="lens-empty"><h2>${esc(t(lang, "matrix.title", { n: 0 }))}</h2><p>${esc(t(lang, "matrix.empty"))}</p></div>`;
    return;
  }
  const ro = Boolean(model.read_only);
  const gapsOnly = Boolean(appState.matrixGapsOnly || appState.onlyProblems);

  const tables = mats
    .map((m) => {
      const colsHead = (m.cols || []).map((c) => `<th>${esc(c)}</th>`).join("");
      const bodyRows = (m.rows || [])
        .map((rName, rIdx) => {
          const cellsHtml = (m.cols || [])
            .map((cName, cIdx) => {
              const key = `${rIdx}:${cIdx}`;
              const cell = (m.cells || {})[key] || null;
              const status = classifyCell(cell);
              if (gapsOnly && status === "green") {
                return `<td class="matrix-cell muted">—</td>`;
              }
              const icon = status === "green" ? "✓" : status === "yellow" ? "▲" : "✕";
              const titleText = cell ? cell.expect : t(lang, "matrix.gap_label");
              const ownerHtml = cell ? `<span class="tag">${esc(cell.owner)}</span>` : "";
              const testHtml = cell?.test
                ? `<span class="panel-summary">${esc(cell.test)}</span>`
                : status === "yellow"
                ? `<span class="panel-summary">${esc(t(lang, "matrix.no_test"))}</span>`
                : "";
              const editLabel = cell ? t(lang, "matrix.edit_cell") : t(lang, "matrix.add_cell");
              return `<td class="matrix-cell ${status}" data-matrix="${esc(m.id)}" data-row="${rIdx}" data-col="${cIdx}" data-owner="${esc(cell?.owner || "")}" data-expect="${esc(cell?.expect || "")}" data-test="${esc(cell?.test || "")}">
                <div class="matrix-cell-top">
                  <span class="sym-badge ${status}">${icon}</span>
                  <strong>${esc(titleText)}</strong>
                </div>
                <div class="matrix-cell-meta">${ownerHtml}${testHtml}</div>
                <div class="matrix-cell-actions">
                  <button type="button" class="link-chip btn-matrix-edit" ${ro ? "disabled" : ""}>${esc(editLabel)}</button>
                </div>
              </td>`;
            })
            .join("");
          return `<tr><th>${esc(rName)}</th>${cellsHtml}</tr>`;
        })
        .join("");

      return `<article class="lens-card">
        <div class="lens-card-head">
          <h3>${esc(m.name)} <span class="tag">${esc(m.id)}</span></h3>
        </div>
        <div class="lens-table-scroll">
          <table class="matrix-table">
            <thead><tr><th></th>${colsHead}</tr></thead>
            <tbody>${bodyRows}</tbody>
          </table>
        </div>
      </article>`;
    })
    .join("");

  container.innerHTML = `<div class="lens-wrap">
    <div class="lens-header">
      <div><h2>${esc(t(lang, "matrix.title", { n: mats.length }))}</h2><p class="panel-summary">${esc(t(lang, "matrix.subtitle"))}</p></div>
      <label class="lens-toggle"><input id="chk-matrix-gaps" type="checkbox"${gapsOnly ? " checked" : ""}/> <span>${esc(t(lang, "matrix.gaps_only"))}</span></label>
    </div>
    <div class="lens-stack">${tables}</div>
  </div>`;

  container.querySelector("#chk-matrix-gaps")?.addEventListener("change", (ev) => {
    handlers.onToggleMatrixGaps(Boolean(ev.target.checked));
  });
  container.querySelectorAll(".matrix-cell[data-matrix]").forEach((td) => {
    td.addEventListener("click", (ev) => {
      const mId = td.getAttribute("data-matrix");
      const rIdx = td.getAttribute("data-row");
      const cIdx = td.getAttribute("data-col");
      const owner = td.getAttribute("data-owner") || "";
      const expect = td.getAttribute("data-expect") || "";
      const test = td.getAttribute("data-test") || "";
      if (ev.target.closest(".btn-matrix-edit")) {
        handlers.onEditMatrixCell({ matrixId: mId, rowIdx: rIdx, colIdx: cIdx, owner, expect, test });
        return;
      }
      if (owner) handlers.onSelectBlock(owner);
      else handlers.onPrepareMatrixAi({ matrixId: mId, rowIdx: rIdx, colIdx: cIdx });
    });
  });
}

function renderCatalogRows(tbody, countEl, model, lang, query, zoneFilter, healthFilter, onlyProblems) {
  const q = query.trim().toLowerCase();
  const blocks = model?.blocks || [];
  const filtered = blocks.filter((b) => {
    if (onlyProblems && b.health === "green") return false;
    if (zoneFilter && b.zone !== zoneFilter) return false;
    if (healthFilter && b.health !== healthFilter) return false;
    if (!q) return true;
    return (
      b.id.toLowerCase().includes(q) ||
      b.zone.toLowerCase().includes(q) ||
      (b.summary || "").toLowerCase().includes(q) ||
      (b.facade || "").toLowerCase().includes(q) ||
      (b.tags || []).some((tg) => tg.toLowerCase().includes(q)) ||
      (b.symbols || []).some((s) => s.toLowerCase().includes(q))
    );
  });

  if (countEl) {
    countEl.textContent = t(lang, "catalog.title", { shown: filtered.length, total: blocks.length });
  }
  if (!filtered.length) {
    tbody.innerHTML = `<tr><td colspan="7" class="panel-summary">${esc(t(lang, "catalog.empty"))}</td></tr>`;
    return;
  }
  tbody.innerHTML = filtered
    .map((b) => {
      const icon = b.health === "red" ? "✕" : b.health === "yellow" ? "▲" : "✓";
      const syms = (b.symbols || []).slice(0, 4).join(", ") + ((b.symbols || []).length > 4 ? ` (+${b.symbols.length - 4})` : "");
      const tags = (b.tags || []).map((tg) => `<span class="tag">${esc(tg)}</span>`).join(" ");
      return `<tr class="catalog-row" data-block="${esc(b.id)}">
        <td><span class="sym-badge ${esc(b.health)}">${icon}</span> <strong>${esc(b.id)}</strong></td>
        <td><span class="tag">${esc(b.zone)}</span></td>
        <td>${esc(b.summary)}</td>
        <td><code>${esc(b.facade || "-")}</code></td>
        <td>${b.file_count} f · ${b.max_file_lines}/${model.max_file_lines}</td>
        <td><code>${esc(syms || "-")}</code></td>
        <td>${tags || "-"}</td>
      </tr>`;
    })
    .join("");
}

function renderCatalogLens(container, appState, handlers) {
  const model = appState.model;
  const lang = appState.lang;
  const zones = model?.zones || [];
  const q = appState.catalogQuery || "";
  const zf = appState.catalogZone || "";
  const hf = appState.catalogHealth || "";

  if (!container.querySelector("#catalog-table") || container.dataset.catalogLang !== lang) {
    container.dataset.catalogLang = lang;
    const zoneOpts = [
      `<option value="">${esc(t(lang, "catalog.all_zones"))}</option>`,
      ...zones.map((z) => `<option value="${esc(z.id)}">${esc(z.name)} (${esc(z.id)})</option>`),
    ].join("");
    container.innerHTML = `<div class="lens-wrap">
      <div class="lens-header">
        <div><h2 id="catalog-heading"></h2><p class="panel-summary">${esc(t(lang, "catalog.subtitle"))}</p></div>
        <div class="catalog-filters">
          <input id="catalog-search" type="search" value="${esc(q)}" placeholder="${esc(t(lang, "catalog.search_ph"))}" />
          <select id="catalog-zone">${zoneOpts}</select>
          <select id="catalog-health">
            <option value="">${esc(t(lang, "catalog.all_health"))}</option>
            <option value="red">${esc(t(lang, "status.red"))}</option>
            <option value="yellow">${esc(t(lang, "status.yellow"))}</option>
            <option value="green">${esc(t(lang, "status.green"))}</option>
          </select>
        </div>
      </div>
      <div class="lens-table-scroll">
        <table id="catalog-table" class="catalog-table">
          <thead><tr>
            <th>${esc(t(lang, "catalog.col.block"))}</th>
            <th>${esc(t(lang, "catalog.col.zone"))}</th>
            <th>${esc(t(lang, "catalog.col.summary"))}</th>
            <th>${esc(t(lang, "catalog.col.facade"))}</th>
            <th>${esc(t(lang, "catalog.col.files"))}</th>
            <th>${esc(t(lang, "catalog.col.symbols"))}</th>
            <th>${esc(t(lang, "catalog.col.tags"))}</th>
          </tr></thead>
          <tbody id="catalog-tbody"></tbody>
        </table>
      </div>
    </div>`;

    container.querySelector("#catalog-search").addEventListener("input", (ev) => {
      handlers.onCatalogFilter({ query: ev.target.value });
      renderCatalogRows(
        container.querySelector("#catalog-tbody"),
        container.querySelector("#catalog-heading"),
        appState.model,
        appState.lang,
        ev.target.value,
        appState.catalogZone || "",
        appState.catalogHealth || "",
        appState.onlyProblems,
      );
    });
    container.querySelector("#catalog-zone").addEventListener("change", (ev) => {
      handlers.onCatalogFilter({ zone: ev.target.value });
    });
    container.querySelector("#catalog-health").addEventListener("change", (ev) => {
      handlers.onCatalogFilter({ health: ev.target.value });
    });
    container.querySelector("#catalog-tbody").addEventListener("click", (ev) => {
      const row = ev.target.closest(".catalog-row[data-block]");
      if (row) handlers.onSelectBlock(row.getAttribute("data-block"));
    });
  }

  container.querySelector("#catalog-zone").value = zf;
  container.querySelector("#catalog-health").value = hf;
  renderCatalogRows(
    container.querySelector("#catalog-tbody"),
    container.querySelector("#catalog-heading"),
    model,
    lang,
    q,
    zf,
    hf,
    appState.onlyProblems,
  );
}

function ghostBannerText(appState) {
  const lang = appState.lang;
  if (appState.ghostDiff) {
    const g = appState.ghostDiff;
    return t(lang, "ghost.banner", {
      ref: g.base_ref,
      added: (g.blocks_added || []).length,
      removed: (g.blocks_removed || []).length,
      changed: (g.blocks_changed || []).length,
      edges_add: (g.edges_added || []).length,
      edges_rem: (g.edges_removed || []).length,
    });
  }
  if (appState.ghostError) {
    return t(lang, "ghost.unavailable", { reason: appState.ghostError });
  }
  return "…";
}

export async function loadGhostDiffIntoState(appState, baseInputEl) {
  const base = (baseInputEl?.value || appState.ghostBaseRef || "").trim();
  appState.ghostBaseRef = base;
  const qs = base ? `?base=${encodeURIComponent(base)}` : "";
  try {
    const res = await fetch(`/api/diff${qs}`, { cache: "no-store" });
    const data = await res.json();
    if (data.available) {
      appState.ghostDiff = data.diff;
      appState.ghostError = null;
      if (data.diff?.base_ref && baseInputEl) {
        baseInputEl.value = data.diff.base_ref;
        appState.ghostBaseRef = data.diff.base_ref;
      }
    } else {
      appState.ghostDiff = null;
      appState.ghostError = data.reason || "ej tillgänglig";
    }
  } catch (err) {
    appState.ghostDiff = null;
    appState.ghostError = err.message;
  }
}

export function createLensHandlers({ appState, panelHandlers, mapCanvas, actions, syncView, showToast }) {
  return {
    onSelectBlock: panelHandlers.onSelectBlock,
    onShowOnMap(blockId) {
      Object.assign(appState, { decisionMode: "map", activeLens: "map", showPortfolio: false });
      panelHandlers.onSelectBlock(blockId);
      mapCanvas.fitAll();
    },
    onShowFlowOnMap(flowId) {
      Object.assign(appState, { decisionMode: "map", activeLens: "map", showPortfolio: false, zoomLevel: "city", activeFlowId: flowId || null });
      syncView();
      mapCanvas.fitAll();
    },
    onToggleMatrixGaps(val) {
      appState.matrixGapsOnly = val;
      syncView();
    },
    onEditMatrixCell(preset) {
      actions.openNewMatrixModal(preset.owner || "", preset);
    },
    onPrepareMatrixAi({ matrixId, rowIdx, colIdx }) {
      appState.customIntent = appState.lang === "en"
        ? `Fill missing edge-case ${matrixId}[${rowIdx}:${colIdx}] with expected behavior and test.`
        : `Fyll i saknat kantfall ${matrixId}[${rowIdx}:${colIdx}] med förväntat beteende och test.`;
      showToast(t(appState.lang, "matrix.ask_ai"));
      syncView();
    },
    onCatalogFilter({ query, zone, health }) {
      if (query !== undefined) {
        appState.catalogQuery = query;
        return;
      }
      if (zone !== undefined) appState.catalogZone = zone;
      if (health !== undefined) appState.catalogHealth = health;
      syncView();
    },
  };
}

export function updateTopbarView(els, appState) {
  const m = appState.model;
  if (!m) return;
  const lang = appState.lang;
  els.projectName.textContent = m.project;
  els.readonlyBadge.classList.toggle("hidden", !m.read_only);

  const problemCount = m.red_count + m.yellow_count;
  els.healthPill.className = `badge badge-health ${m.red_count > 0 ? "red" : m.yellow_count > 0 ? "yellow" : "green"}`;
  els.healthPill.textContent =
    m.red_count > 0
      ? `${statusGlyph("red", "active")} ${t(lang, "health.red_n", { n: m.red_count })}`
      : m.yellow_count > 0
      ? `${statusGlyph("yellow", "active")} ${t(lang, "health.yellow_n", { n: m.yellow_count })}`
      : `${statusGlyph("green", "active")} ${t(lang, "health.green")}`;

  els.countZones.textContent = String(m.zones.length);
  els.countBlocks.textContent = String(m.block_count);
  els.countProblems.textContent = String(problemCount);
  els.countRedundant.textContent = String(m.redundant_edge_count);
  const inboxCount = (m.unmapped_files || []).length + (m.proposals || []).length;
  els.countDrift.textContent = String(inboxCount);
  els.countDocs.textContent = String((m.docs || []).length);

  els.btnZoomSystem.classList.toggle("active", appState.zoomLevel === "system");
  els.btnZoomCity.classList.toggle("active", appState.zoomLevel === "city");
  els.btnProblems.classList.toggle("active", appState.onlyProblems);
  els.btnProblems.setAttribute("aria-pressed", String(appState.onlyProblems));
  els.btnProblems.classList.toggle("has-alert", m.red_count > 0);
  els.btnDetours.classList.toggle("active", appState.hideDetours);
  els.btnDetours.setAttribute("aria-pressed", String(appState.hideDetours));
  els.btnDrift.classList.toggle("active", appState.showDrift);
  els.btnDrift.classList.toggle("has-alert", inboxCount > 0);
  els.btnDrift.setAttribute("aria-pressed", String(appState.showDrift));
  els.btnDocs.classList.toggle("active", appState.showDocs);
  els.btnDocs.setAttribute("aria-pressed", String(appState.showDocs));
  els.btnTrend?.classList.toggle("active", appState.showTrend);
  els.btnTrend?.setAttribute("aria-pressed", String(appState.showTrend));
  els.btnCleanup?.classList.toggle("active", appState.showCleanup);
  els.btnCleanup?.setAttribute("aria-pressed", String(appState.showCleanup));
  if (els.countCleanup) {
    const rep = appState.cleanupState?.report;
    const total = rep ? (rep.unused_file_count || 0) + (rep.unused_symbol_count || 0) + (rep.deprecated_block_count || 0) : 0;
    els.countCleanup.textContent = String(total);
    els.countCleanup.classList.toggle("hidden", !rep);
  }
  els.btnHeat?.classList.toggle("active", appState.showHeat);
  els.btnHeat?.setAttribute("aria-pressed", String(appState.showHeat));
  els.heatWindowGroup?.classList.toggle("hidden", !appState.showHeat);
  els.btnHeat30?.classList.toggle("active", appState.heatDays !== 90);
  els.btnHeat90?.classList.toggle("active", appState.heatDays === 90);
  if (els.countHeat) {
    const hRep = appState.heatState?.available ? appState.heatState?.report : null;
    const hCount = hRep ? (hRep.hidden_couplings || []).length : 0;
    els.countHeat.textContent = String(hCount);
    els.countHeat.classList.toggle("hidden", !hRep);
  }
  const heatLegendActive = Boolean(
    appState.showHeat &&
    appState.heatState?.available &&
    appState.heatState?.report &&
    (appState.heatState.report.blocks || []).length > 0
  );
  els.legendHeatGroup?.classList.toggle("hidden", !heatLegendActive);
  els.btnTheme.classList.toggle("active", appState.theme === "colorblind");
  els.btnTheme.setAttribute("aria-pressed", String(appState.theme === "colorblind"));
  if (els.selectTheme) els.selectTheme.value = appState.theme;
  els.btnGhost?.classList.toggle("active", appState.showGhost);
  els.btnGhost?.setAttribute("aria-pressed", String(appState.showGhost));
  els.btnReview?.classList.toggle("active", appState.showReview);
  els.btnReview?.setAttribute("aria-pressed", String(appState.showReview));
  els.btnHotspots?.classList.toggle("active", appState.showHotspots);
  els.btnHotspots?.setAttribute("aria-pressed", String(appState.showHotspots));
  els.btnState?.classList.toggle("active", appState.showState);
  els.btnState?.setAttribute("aria-pressed", String(appState.showState));
  els.ghostRefGroup?.classList.toggle("hidden", !appState.showGhost);
  for (const btn of els.lensBtns) {
    btn.classList.toggle("active", btn.getAttribute("data-lens") === appState.activeLens);
  }
  const flowOverlay = appState.activeFlowId ? buildActiveFlowOverlay(m, appState.activeFlowId) : null;
  updateCalmTopbarControls(els, appState, flowOverlay);

  if (appState.showGhost && els.ghostBanner && els.ghostBannerText && !appState.showPortfolio) {
    els.ghostBanner.classList.remove("hidden");
    els.ghostBannerText.textContent = ghostBannerText(appState);
  } else {
    els.ghostBanner?.classList.add("hidden");
  }

  els.btnLangSv.classList.toggle("active", lang === "sv");
  els.btnLangEn.classList.toggle("active", lang === "en");

  if (appState.spotlightPrimary) {
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = t(lang, "banner.spotlight", { id: appState.spotlightPrimary });
  } else if (appState.showHeat && appState.selectedHeatPair) {
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = t(lang, "banner.heat_pair", {
      a: appState.selectedHeatPair.block_a,
      b: appState.selectedHeatPair.block_b,
    });
  } else if ((flowOverlay || (appState.showWhatif && appState.whatifState?.result)) && appState.activeLens === "map" && !appState.showPortfolio) {
    // Banner text set inside updateCalmTopbarControls.
  } else if (appState.showHeat && appState.heatState?.available && appState.heatState?.report) {
    const hLen = (appState.heatState.report.hidden_couplings || []).length;
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = t(lang, hLen === 1 ? "banner.heat_one" : "banner.heat_many", {
      days: appState.heatState.report.window_days,
      n: hLen,
    });
  } else if (appState.selectedEdge) {
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = t(lang, "banner.edge", {
      from: appState.selectedEdge.from,
      to: appState.selectedEdge.to,
    });
  } else if (appState.selectedZoneId) {
    const z = m.zones.find((item) => item.id === appState.selectedZoneId);
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = t(lang, "banner.zone", { name: z ? z.name : appState.selectedZoneId });
  } else {
    els.stageBanner.classList.add("hidden");
  }
}

export function renderLensStage(containerEl, appState, handlers) {
  if (!containerEl) return;
  const lens = appState.activeLens || "map";
  if (lens !== "blocks") containerEl.dataset.lensMode = lens;
  else if (containerEl.dataset.lensMode !== "blocks") {
    containerEl.innerHTML = "";
    containerEl.dataset.lensMode = "blocks";
  }

  if (lens === "flows") {
    renderFlowsLens(containerEl, appState.model, appState.lang, appState.onlyProblems, handlers);
  } else if (lens === "matrix") {
    renderMatrixLens(containerEl, appState, handlers);
  } else if (lens === "blocks") {
    renderCatalogLens(containerEl, appState, handlers);
  }
}
