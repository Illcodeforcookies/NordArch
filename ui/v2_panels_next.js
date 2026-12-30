import { buildActiveFlowOverlay } from "./canvas_flows.js";
import { buildActiveWhatifOverlay } from "./canvas_whatif.js";
import { esc, formatRemediationText, t } from "./i18n.js";

let planSeq = 0;
let dataflowSeq = 0;

export async function fetchV2Json(url, options = {}) {
  try {
    const res = await fetch(url, { cache: "no-store", ...options });
    if (res.status === 404) {
      return { ok: false, notAvailable: true, status: 404, data: null, error: null };
    }
    let data = {};
    try {
      data = await res.json();
    } catch (parseErr) {
      console.warn(`V2 JSON parse failed for ${url}:`, parseErr);
      data = {};
    }
    if (!res.ok) {
      return { ok: false, notAvailable: false, status: res.status, data: null, error: data.error || `HTTP ${res.status}` };
    }
    return { ok: true, notAvailable: false, status: res.status, data, error: null };
  } catch (err) {
    return { ok: false, notAvailable: false, status: 0, data: null, error: err.message || String(err) };
  }
}

export function renderNotReadyCard(route, lang) {
  return `<div class="v2-not-ready">
    <strong>${esc(t(lang, "v2.not_ready_title"))}</strong>
    <span class="panel-summary">${esc(t(lang, "v2.not_ready_desc", { route }))}</span>
  </div>`;
}

// --- Action Plan (/api/plan) ---

export async function loadPlanState(appState, syncView) {
  const reqId = ++planSeq;
  appState.planState = { ...(appState.planState || {}), loading: true, error: null, notAvailable: false };
  syncView();
  const lang = encodeURIComponent(appState.lang || "en");
  const res = await fetchV2Json(`/api/plan?lang=${lang}`);
  if (reqId !== planSeq) return;
  if (res.notAvailable) {
    appState.planState = { loading: false, error: null, notAvailable: true, report: null };
  } else if (!res.ok) {
    appState.planState = { loading: false, error: res.error, notAvailable: false, report: null };
  } else {
    appState.planState = { loading: false, error: null, notAvailable: false, report: res.data };
  }
  syncView();
}

export function renderPlanPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const st = appState.planState || {};
  const rep = st.report;
  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "plan.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(t(lang, "plan.title"))}</h2>
      <button id="btn-refresh-plan" type="button" class="ghost-btn"${st.loading ? " disabled" : ""}>${esc(t(lang, "plan.refresh"))}</button>
    </div>
    <p class="panel-summary">${esc(t(lang, "plan.desc"))}</p>
  </div>`;

  if (st.loading && !rep) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "plan.loading"))}</p>`;
  } else if (st.notAvailable) {
    panelEl.innerHTML = `${header}${renderNotReadyCard("/api/plan", lang)}`;
  } else if (st.error) {
    panelEl.innerHTML = `${header}<div class="finding-card red">${esc(st.error)}</div>`;
  } else {
    const steps = Array.isArray(rep?.steps) ? rep.steps : [];
    const summary = `<div class="tag-row"><span class="tag">${esc(t(lang, "plan.summary", { steps: steps.length, findings: rep?.total_findings || 0 }))}</span></div>`;
    const listHtml = steps.length
      ? steps.map((s, idx) => `<div class="v2-card accent">
          <div class="v2-card-head">
            <span class="v2-rank">#${esc(s.order ?? idx + 1)}</span>
            ${s.block_id ? `<button type="button" class="link-chip" data-jump="${esc(s.block_id)}">${esc(s.block_id)}</button>` : ""}
            ${s.kind ? `<span class="tag">${esc(s.kind)}</span>` : ""}
            <span class="tag">${esc(t(lang, "plan.impact", { n: s.impact_count || 0 }))}</span>
          </div>
          <strong>${esc(formatRemediationText(s, "title", lang))}</strong>
          ${s.detail ? `<div class="panel-summary">${esc(formatRemediationText(s, "detail", lang))}</div>` : ""}
          ${(s.files || []).length ? `<div class="cleanup-subpath">${esc((s.files || []).slice(0, 4).join(", "))}</div>` : ""}
          <button type="button" class="ghost-btn v2-copy-btn" data-plan-idx="${idx}">${esc(t(lang, "plan.copy_prompt"))}</button>
        </div>`).join("")
      : `<p class="panel-summary">${esc(t(lang, "plan.empty"))}</p>`;
    panelEl.innerHTML = `${header}${summary}<div class="v2-list">${listHtml}</div>`;
  }

  panelEl.querySelector("#btn-refresh-plan")?.addEventListener("click", () => handlers.onRefreshPlan());
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
  panelEl.querySelectorAll("[data-plan-idx]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const step = rep?.steps?.[Number(btn.getAttribute("data-plan-idx"))];
      if (!step) return;
      const text = lang === "en" ? (step.prompt_en || step.prompt_sv || "") : (step.prompt_sv || step.prompt_en || "");
      if (text) handlers.onCopyMission(text);
    });
  });
}

// --- Dataflow (/api/dataflow) ---

export async function loadDataflowState(appState, syncView) {
  const reqId = ++dataflowSeq;
  appState.dataflowState = { ...(appState.dataflowState || {}), loading: true, error: null, notAvailable: false };
  syncView();
  const res = await fetchV2Json("/api/dataflow");
  if (reqId !== dataflowSeq) return;
  if (res.notAvailable) {
    appState.dataflowState = { loading: false, error: null, notAvailable: true, report: null };
  } else if (!res.ok) {
    appState.dataflowState = { loading: false, error: res.error, notAvailable: false, report: null };
  } else {
    appState.dataflowState = { loading: false, error: null, notAvailable: false, report: res.data };
  }
  syncView();
}

export function renderDataflowPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const st = appState.dataflowState || {};
  const rep = st.report;
  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "dataflow.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(t(lang, "dataflow.title"))}</h2>
      <button id="btn-refresh-dataflow" type="button" class="ghost-btn"${st.loading ? " disabled" : ""}>${esc(t(lang, "dataflow.refresh"))}</button>
    </div>
    <p class="panel-summary">${esc(t(lang, "dataflow.desc"))}</p>
  </div>`;

  if (st.loading && !rep) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "dataflow.loading"))}</p>`;
  } else if (st.notAvailable) {
    panelEl.innerHTML = `${header}${renderNotReadyCard("/api/dataflow", lang)}`;
  } else if (st.error) {
    panelEl.innerHTML = `${header}<div class="finding-card red">${esc(st.error)}</div>`;
  } else {
    const tables = Array.isArray(rep?.tables) ? rep.tables : [];
    const bindings = Array.isArray(rep?.axaml_bindings) ? rep.axaml_bindings : [];
    const chipList = (arr) => (arr || []).length
      ? arr.map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`).join("")
      : `<span class="panel-summary">${esc(t(lang, "dataflow.none"))}</span>`;

    const tablesHtml = tables.length
      ? tables.map((tb) => `<div class="v2-card${tb.multi_writer ? " yellow" : ""}">
          <div class="v2-card-head">
            <strong><code>${esc(tb.table || "")}</code></strong>
            ${tb.multi_writer ? `<span class="badge badge-health yellow">▲ ${esc(t(lang, "dataflow.multi_writer"))}</span>` : ""}
          </div>
          <div class="v2-io-row"><span class="v2-io-label">${esc(t(lang, "dataflow.writers"))}</span>${chipList(tb.writers)}</div>
          <div class="v2-io-row"><span class="v2-io-label">${esc(t(lang, "dataflow.readers"))}</span>${chipList(tb.readers)}</div>
        </div>`).join("")
      : `<p class="panel-summary">${esc(t(lang, "dataflow.tables_empty"))}</p>`;

    const bindHtml = bindings.length
      ? bindings.map((ax) => {
        const cls = ax.status === "ok" ? "green" : ax.status === "missing" || ax.status === "error" ? "red" : "yellow";
        return `<div class="v2-card ${cls}">
          <div class="v2-card-head">
            <code>${esc(ax.data_type ? `${ax.data_type}.${ax.property}` : (ax.property || ""))}</code>
            <span class="badge badge-health ${cls}">${esc(ax.status || "")}</span>
          </div>
          <div class="v2-io-row">
            ${ax.block_id ? `<button type="button" class="link-chip" data-jump="${esc(ax.block_id)}">${esc(ax.block_id)}</button>` : ""}
            <span class="cleanup-subpath">${esc(ax.file || "")}</span>
          </div>
        </div>`;
      }).join("")
      : `<p class="panel-summary">${esc(t(lang, "dataflow.axaml_empty"))}</p>`;

    panelEl.innerHTML = `${header}
      <div class="section-block"><h3 class="section-title">${esc(t(lang, "dataflow.tables_title", { n: tables.length }))}</h3><div class="v2-list">${tablesHtml}</div></div>
      <div class="section-block"><h3 class="section-title">${esc(t(lang, "dataflow.axaml_title", { n: bindings.length }))}</h3><div class="v2-list">${bindHtml}</div></div>`;
  }

  panelEl.querySelector("#btn-refresh-dataflow")?.addEventListener("click", () => handlers.onRefreshDataflow());
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
}

// --- Shared Calm Topbar Sync ---

export function updateCalmTopbarControls(els, appState, flowOverlay) {
  const m = appState.model;
  if (!m) return;
  const lang = appState.lang;
  const mode = appState.decisionMode || "map";
  const inboxCount = (m.unmapped_files || []).length + (m.proposals || []).length;
  const missionActive = Boolean(appState.missionState?.data?.active);

  for (const btn of els.modeBtns || []) {
    const active = btn.getAttribute("data-mode") === mode && !appState.showPortfolio;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  }
  els.subbarMap?.classList.toggle("hidden", mode !== "map" || appState.showPortfolio);
  els.subbarApprove?.classList.toggle("hidden", mode !== "approve" || appState.showPortfolio);
  els.subbarNext?.classList.toggle("hidden", mode !== "next" || appState.showPortfolio);
  els.toolsPopover?.classList.toggle("hidden", !appState.toolsMenuOpen);
  els.btnToolsMenu?.classList.toggle("active", Boolean(appState.toolsMenuOpen));
  els.btnToolsMenu?.setAttribute("aria-expanded", String(Boolean(appState.toolsMenuOpen)));

  if (els.badgeApprove) {
    if (inboxCount > 0) {
      els.badgeApprove.textContent = String(inboxCount);
      els.badgeApprove.className = "mode-badge";
      els.badgeApprove.classList.remove("hidden");
    } else if (missionActive) {
      els.badgeApprove.textContent = "🔒";
      els.badgeApprove.className = "mode-badge is-locked";
      els.badgeApprove.classList.remove("hidden");
    } else {
      els.badgeApprove.classList.add("hidden");
    }
  }
  if (els.approveStatusPill) {
    els.approveStatusPill.textContent = missionActive
      ? `🔒 ${t(lang, "approve.status_mission")}`
      : inboxCount > 0
        ? t(lang, "approve.status_inbox", { n: inboxCount })
        : `✓ ${t(lang, "approve.status_clean")}`;
    els.approveStatusPill.classList.toggle("is-alert", inboxCount > 0);
    els.approveStatusPill.classList.toggle("is-locked", missionActive && inboxCount === 0);
  }

  els.btnMission?.classList.toggle("active", Boolean(appState.showMission));
  els.btnMission?.setAttribute("aria-pressed", String(Boolean(appState.showMission)));
  els.btnWhatif?.classList.toggle("active", Boolean(appState.showWhatif));
  els.btnWhatif?.setAttribute("aria-pressed", String(Boolean(appState.showWhatif)));
  els.btnPlan?.classList.toggle("active", Boolean(appState.showPlan));
  els.btnPlan?.setAttribute("aria-pressed", String(Boolean(appState.showPlan)));
  els.btnDataflow?.classList.toggle("active", Boolean(appState.showDataflow));
  els.btnDataflow?.setAttribute("aria-pressed", String(Boolean(appState.showDataflow)));
  els.btnOpenProject?.classList.toggle("active", Boolean(appState.showPortfolio));

  if (els.selectMapFlow) {
    const flows = m.flows || [];
    const sig = `${lang}:${flows.map((f) => `${f.id}:${f.name}`).join("|")}`;
    if (els.selectMapFlow.dataset.flowSig !== sig) {
      els.selectMapFlow.dataset.flowSig = sig;
      els.selectMapFlow.innerHTML = [
        `<option value="">${esc(t(lang, "flow.map_none"))}</option>`,
        ...flows.map((f) => `<option value="${esc(f.id)}">${esc(t(lang, "flow.map_prefix", { name: f.name }))}</option>`),
      ].join("");
    }
    els.selectMapFlow.value = appState.activeFlowId || "";
    els.selectMapFlow.classList.toggle("is-active", Boolean(appState.activeFlowId));
  }

  const onPortfolio = Boolean(appState.showPortfolio);
  const onMap = appState.activeLens === "map" && !onPortfolio;
  els.workspace?.classList.toggle("portfolio-open", onPortfolio);
  els.portfolioStage?.classList.toggle("hidden", !onPortfolio);
  els.canvasStage?.classList.toggle("hidden", !onMap);
  els.lensStage?.classList.toggle("hidden", onPortfolio || onMap);
  els.sidePanel?.classList.toggle("hidden", onPortfolio);

  if (els.lensReturnBar && els.lensActiveBadge) {
    const showLensBack = !onPortfolio && appState.activeLens !== "map";
    els.lensReturnBar.classList.toggle("hidden", !showLensBack);
    if (showLensBack) {
      const name = t(lang, `lens.${appState.activeLens}`);
      els.lensActiveBadge.textContent = t(lang, "tools.lens_badge", { name });
    }
  }

  if (flowOverlay && onMap && !appState.spotlightPrimary && !(appState.showHeat && appState.selectedHeatPair)) {
    const verdict = t(lang, flowOverlay.actualOverBudget ? "banner.flow_over" : "banner.flow_ok");
    const msg = flowOverlay.actualTotalMs !== null
      ? t(lang, "banner.flow_actual", {
          name: flowOverlay.flow.name,
          steps: flowOverlay.stepCount,
          actual: Math.round(flowOverlay.actualTotalMs),
          budget: Math.round(flowOverlay.budgetMs),
          planned: Math.round(flowOverlay.plannedTotalMs),
        })
      : t(lang, "banner.flow_planned", {
          name: flowOverlay.flow.name,
          steps: flowOverlay.stepCount,
          planned: Math.round(flowOverlay.plannedTotalMs),
          budget: Math.round(flowOverlay.budgetMs),
        });
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = `${msg} · ${verdict}`;
  } else if (appState.showWhatif && appState.whatifState?.result && onMap && !appState.spotlightPrimary && !(appState.showHeat && appState.selectedHeatPair)) {
    const wf = buildActiveWhatifOverlay(appState.whatifState);
    if (wf) {
      const dr = wf.deltaRed >= 0 ? `+${wf.deltaRed}` : String(wf.deltaRed);
      const txt = wf.op?.op === "move_block"
        ? t(lang, "whatif.banner_move", { block: wf.op.block || "", to_zone: wf.op.to_zone || "", delta_red: dr, cycles: wf.newCyclesCount })
        : t(lang, "whatif.banner_edge", { from: wf.op?.from || "", to: wf.op?.to || "", delta_red: dr, cycles: wf.newCyclesCount });
      els.stageBanner.classList.remove("hidden");
      els.stageBannerText.textContent = txt;
    }
  }
}

export function renderActiveFlowPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const overlay = buildActiveFlowOverlay(appState.model, appState.activeFlowId);
  if (!overlay) return;
  const { flow, stepCount, budgetMs, plannedTotalMs, actualTotalMs, actualOverBudget } = overlay;
  const maxStepMs = Math.max(1, ...flow.steps.map((s) => Number(s.actual_ms ?? s.budget_ms ?? 0)));
  const budgetTxt = actualTotalMs !== null
    ? t(lang, "flow_panel.budget_actual", {
        actual: Math.round(actualTotalMs),
        budget: Math.round(budgetMs),
        planned: Math.round(plannedTotalMs),
      })
    : t(lang, "flow_panel.budget_planned", {
        planned: Math.round(plannedTotalMs),
        budget: Math.round(budgetMs),
      });
  const verdictTxt = t(lang, actualOverBudget ? "banner.flow_over" : "banner.flow_ok");

  const stepsHtml = flow.steps.map((st, idx) => {
    const order = idx + 1;
    const stepBudget = Number(st.budget_ms || 0);
    const stepActual = Number.isFinite(Number(st.actual_ms)) ? Number(st.actual_ms) : null;
    const isOver = stepActual !== null && stepBudget > 0 && stepActual > stepBudget;
    const shownMs = stepActual !== null ? stepActual : stepBudget;
    const pct = Math.max(4, Math.min(100, Math.round((shownMs / maxStepMs) * 100)));
    const msTag = stepActual !== null
      ? t(lang, "flow_panel.step_actual", { actual: Math.round(stepActual), planned: Math.round(stepBudget) })
      : t(lang, "flow_panel.step_planned", { planned: Math.round(stepBudget) });
    return `<div class="v2-card ${isOver ? "red" : "accent"}">
      <div class="v2-card-head">
        <span class="v2-rank">${order}</span>
        <button type="button" class="link-chip" data-jump="${esc(st.block)}">${esc(st.block)}</button>
        <span class="tag">${esc(msTag)}</span>
      </div>
      ${st.action ? `<div class="panel-summary">${esc(st.action)}</div>` : ""}
      <div class="flow-bar-track"><div class="flow-bar-fill ${isOver ? "red" : "green"}" style="width: ${pct}%"></div></div>
    </div>`;
  }).join("");

  panelEl.innerHTML = `<div class="panel-header">
      <div class="panel-kicker">${esc(t(lang, "flow_panel.kicker"))}</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(flow.name)}</h2>
        <button id="btn-clear-flow-panel" type="button" class="ghost-btn">${esc(t(lang, "flow_panel.close"))}</button>
      </div>
      <p class="panel-summary">${esc(t(lang, "flow_panel.trigger", { trigger: flow.trigger || "" }))}</p>
      <div class="tag-row">
        <span class="badge badge-health ${actualOverBudget ? "red" : "green"}">${esc(verdictTxt)}</span>
        <span class="tag">${esc(budgetTxt)}</span>
      </div>
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "flow_panel.steps_title", { n: stepCount }))}</h3>
      <div class="v2-list">${stepsHtml}</div>
    </div>`;

  panelEl.querySelector("#btn-clear-flow-panel")?.addEventListener("click", () => handlers.onClearFlow?.());
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
}
