import { esc, formatSplitReason, formatWhatifSummary, t } from "./i18n.js";
import {
  fetchV2Json,
  loadDataflowState,
  loadPlanState,
  renderActiveFlowPanel,
  renderDataflowPanel,
  renderNotReadyCard,
  renderPlanPanel,
  updateCalmTopbarControls,
} from "./v2_panels_next.js";

export {
  loadDataflowState,
  loadPlanState,
  renderActiveFlowPanel,
  renderDataflowPanel,
  renderPlanPanel,
  updateCalmTopbarControls,
};

let missionSeq = 0;
let splitSeq = 0;

function signed(n) {
  const v = Number(n || 0);
  return v > 0 ? `+${v}` : String(v);
}

function renderListSection(title, items, cls = "") {
  const rows = (items || []).length
    ? items.map((item) => `<div class="finding-card ${cls}">${esc(item)}</div>`).join("")
    : "";
  return rows ? `<div class="section-block"><h3 class="section-title">${esc(title)}</h3>${rows}</div>` : "";
}

// --- 1. Mission Lock (/api/mission) ---

export async function loadMissionState(appState, syncView) {
  const reqId = ++missionSeq;
  const prev = appState.missionState || {};
  appState.missionState = { ...prev, loading: true, error: null, notAvailable: false };
  syncView();
  const res = await fetchV2Json("/api/mission");
  if (reqId !== missionSeq) return;
  if (res.notAvailable) {
    appState.missionState = { loading: false, error: null, notAvailable: true, data: null };
  } else if (!res.ok) {
    appState.missionState = { loading: false, error: res.error, notAvailable: false, data: null };
  } else {
    appState.missionState = { loading: false, error: null, notAvailable: false, data: res.data };
  }
  syncView();
}

export async function saveMissionState(appState, payload, syncView, showToast) {
  const res = await fetchV2Json("/api/mission", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  if (res.notAvailable) {
    appState.missionState = { loading: false, error: null, notAvailable: true, data: null };
    syncView();
    return false;
  }
  if (!res.ok) {
    showToast(res.error || "HTTP error");
    return false;
  }
  showToast(t(appState.lang, "mission.saved_toast"));
  await loadMissionState(appState, syncView);
  return true;
}

export async function clearMissionState(appState, syncView, showToast) {
  const res = await fetchV2Json("/api/mission/clear", { method: "POST" });
  if (res.notAvailable) {
    appState.missionState = { loading: false, error: null, notAvailable: true, data: null };
    syncView();
    return false;
  }
  if (!res.ok) {
    showToast(res.error || "HTTP error");
    return false;
  }
  showToast(t(appState.lang, "mission.cleared_toast"));
  await loadMissionState(appState, syncView);
  return true;
}

export function renderMissionPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const st = appState.missionState || {};
  const data = st.data;
  const active = Boolean(data?.active);
  const readOnly = Boolean(data?.read_only ?? appState.model?.read_only);
  const dis = readOnly ? " disabled" : "";

  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "mission.panel_kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(t(lang, "mission.panel_title"))}</h2>
      <div class="review-head-btns">
        <span class="badge badge-health ${active ? "yellow" : "green"}">${esc(t(lang, active ? "mission.active_badge" : "mission.inactive_badge"))}</span>
        <button id="btn-refresh-mission" type="button" class="ghost-btn"${st.loading ? " disabled" : ""}>${esc(t(lang, "mission.refresh"))}</button>
      </div>
    </div>
    <p class="panel-summary">${esc(t(lang, "mission.panel_desc"))}</p>
  </div>`;

  if (st.loading && !data) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "mission.loading"))}</p>`;
  } else if (st.notAvailable) {
    panelEl.innerHTML = `${header}${renderNotReadyCard("/api/mission", lang)}`;
  } else if (st.error) {
    panelEl.innerHTML = `${header}<div class="finding-card red">${esc(st.error)}</div>`;
  } else if (active && data?.mission) {
    const chk = data.check;
    const ok = Boolean(chk?.ok);
    const allowed = chk?.allowed_blocks || data.mission.allowed_blocks || [];
    const verdict = chk
      ? `<div class="v2-card ${ok ? "green" : "red"}">
          <div class="v2-card-head">
            <strong>${ok ? "✓" : "✕"} ${esc(t(lang, ok ? "mission.verdict_ok" : "mission.verdict_fail"))}</strong>
            ${chk.verdict ? `<span class="tag">${esc(chk.verdict)}</span>` : ""}
          </div>
          <div class="panel-summary">${esc(chk.title || data.mission.title || "")}</div>
        </div>`
      : `<div class="v2-card accent"><strong>${esc(data.mission.title || "")}</strong></div>`;

    const chips = allowed.map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`).join("");
    const roNote = readOnly ? `<div class="finding-card yellow">${esc(t(lang, "mission.readonly_note"))}</div>` : "";
    const outScope = chk?.out_of_scope_files || [];
    const breaking = chk?.breaking_contracts || [];
    const newRed = chk?.new_red_findings || [];
    const newEdges = chk?.new_edges_out || [];
    const changed = chk?.changed_files || [];
    const cleanNote = chk && !outScope.length && !breaking.length && !newRed.length && !newEdges.length
      ? `<p class="panel-summary">${esc(t(lang, "mission.none_found"))}</p>`
      : "";

    panelEl.innerHTML = `${header}${roNote}${verdict}
      <div class="section-block">
        <h3 class="section-title">${esc(t(lang, "mission.allowed_title", { n: allowed.length }))}</h3>
        <div class="chip-list">${chips}</div>
      </div>
      ${renderListSection(t(lang, "mission.out_of_scope_title", { n: outScope.length }), outScope, "red")}
      ${renderListSection(t(lang, "mission.breaking_title", { n: breaking.length }), breaking, "red")}
      ${renderListSection(t(lang, "mission.new_red_title", { n: newRed.length }), newRed, "red")}
      ${renderListSection(t(lang, "mission.new_edges_title", { n: newEdges.length }), newEdges, "yellow")}
      ${renderListSection(t(lang, "mission.changed_title", { n: changed.length }), changed, "")}
      ${cleanNote}
      <button id="btn-mission-clear" type="button" class="ghost-btn v2-copy-btn"${dis}>${esc(t(lang, "mission.clear_btn"))}</button>`;
  } else {
    const blocks = appState.model?.blocks || [];
    const checklist = blocks
      .map((b) => `<label class="v2-check-row"><input type="checkbox" class="mission-block-chk" value="${esc(b.id)}"${dis} /> <span>${esc(b.id)} <span class="panel-summary">(${esc(b.zone)})</span></span></label>`)
      .join("");
    const roNote = readOnly ? `<div class="finding-card yellow">${esc(t(lang, "mission.readonly_note"))}</div>` : "";
    panelEl.innerHTML = `${header}${roNote}
      <form id="mission-create-form" class="v2-form">
        <label class="form-field">${esc(t(lang, "mission.field_title"))}
          <input id="mission-title-input" type="text" placeholder="${esc(t(lang, "mission.field_title_ph"))}"${dis} />
        </label>
        <div class="section-block">
          <h3 id="mission-blocks-heading" class="section-title">${esc(t(lang, "mission.field_blocks", { n: 0 }))}</h3>
          <div class="v2-block-checklist">${checklist}</div>
        </div>
        <label class="v2-check-row"><input id="mission-forbid-breaking" type="checkbox" checked${dis} /> <span>${esc(t(lang, "mission.rule_breaking"))}</span></label>
        <label class="v2-check-row"><input id="mission-forbid-red" type="checkbox" checked${dis} /> <span>${esc(t(lang, "mission.rule_red"))}</span></label>
        <label class="v2-check-row"><input id="mission-forbid-edges" type="checkbox"${dis} /> <span>${esc(t(lang, "mission.rule_edges"))}</span></label>
        <div id="mission-form-error" class="finding-card red hidden"></div>
        <button id="btn-mission-lock" type="submit" class="primary-btn"${dis}>${esc(t(lang, "mission.lock_btn"))}</button>
      </form>`;
  }

  panelEl.querySelector("#btn-refresh-mission")?.addEventListener("click", () => handlers.onRefreshMission());
  panelEl.querySelector("#btn-mission-clear")?.addEventListener("click", () => handlers.onClearMission());
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
  panelEl.querySelectorAll(".mission-block-chk").forEach((chk) => {
    chk.addEventListener("change", () => {
      const count = panelEl.querySelectorAll(".mission-block-chk:checked").length;
      const h = panelEl.querySelector("#mission-blocks-heading");
      if (h) h.textContent = t(lang, "mission.field_blocks", { n: count });
    });
  });
  panelEl.querySelector("#mission-create-form")?.addEventListener("submit", (ev) => {
    ev.preventDefault();
    const title = (panelEl.querySelector("#mission-title-input")?.value || "").trim();
    const allowed_blocks = [...panelEl.querySelectorAll(".mission-block-chk:checked")].map((el) => el.value);
    const errEl = panelEl.querySelector("#mission-form-error");
    if (!title || !allowed_blocks.length) {
      if (errEl) {
        errEl.textContent = t(lang, "mission.validation_title");
        errEl.classList.remove("hidden");
      }
      return;
    }
    errEl?.classList.add("hidden");
    handlers.onSaveMission({
      title,
      allowed_blocks,
      forbid_breaking_contracts: Boolean(panelEl.querySelector("#mission-forbid-breaking")?.checked),
      forbid_new_red: Boolean(panelEl.querySelector("#mission-forbid-red")?.checked),
      forbid_new_edges_out: Boolean(panelEl.querySelector("#mission-forbid-edges")?.checked),
    });
  });
}

// --- 2. What-If Simulation (/api/whatif) ---

export async function runWhatifSimulation(appState, payload, syncView) {
  appState.whatifState = { ...(appState.whatifState || {}), ...payload, loading: true, error: null, notAvailable: false };
  syncView();
  const lang = encodeURIComponent(appState.lang || "en");
  const res = await fetchV2Json(`/api/whatif?lang=${lang}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  if (res.notAvailable) {
    appState.whatifState = { ...appState.whatifState, loading: false, notAvailable: true, result: null, error: null };
  } else if (!res.ok) {
    appState.whatifState = { ...appState.whatifState, loading: false, notAvailable: false, result: null, error: res.error };
  } else {
    appState.whatifState = { ...appState.whatifState, loading: false, notAvailable: false, result: res.data, error: null };
  }
  syncView();
}

export function renderWhatifPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const blocks = appState.model?.blocks || [];
  const zones = appState.model?.zones || [];
  const st = appState.whatifState || {};
  const op = st.op === "add_edge" ? "add_edge" : "move_block";
  const selBlock = st.block || blocks[0]?.id || "";
  const selZone = st.to_zone || zones[0]?.id || "";
  const selFrom = st.from || blocks[0]?.id || "";
  const selTo = st.to || blocks[1]?.id || blocks[0]?.id || "";

  const bOpts = (selected) => blocks.map((b) => `<option value="${esc(b.id)}"${b.id === selected ? " selected" : ""}>${esc(b.id)}</option>`).join("");
  const zOpts = (selected) => zones.map((z) => `<option value="${esc(z.id)}"${z.id === selected ? " selected" : ""}>${esc(z.name)} (${esc(z.id)})</option>`).join("");

  const fields = op === "move_block"
    ? `<label class="form-field">${esc(t(lang, "whatif.block_label"))}<select id="whatif-block">${bOpts(selBlock)}</select></label>
       <label class="form-field">${esc(t(lang, "whatif.to_zone_label"))}<select id="whatif-to-zone">${zOpts(selZone)}</select></label>`
    : `<label class="form-field">${esc(t(lang, "whatif.from_label"))}<select id="whatif-from">${bOpts(selFrom)}</select></label>
       <label class="form-field">${esc(t(lang, "whatif.to_label"))}<select id="whatif-to">${bOpts(selTo)}</select></label>`;

  let resultHtml = `<p class="panel-summary">${esc(t(lang, "whatif.empty_hint"))}</p>`;
  if (st.loading) {
    resultHtml = `<p class="panel-summary">${esc(t(lang, "whatif.running"))}</p>`;
  } else if (st.notAvailable) {
    resultHtml = renderNotReadyCard("/api/whatif", lang);
  } else if (st.error) {
    resultHtml = `<div class="finding-card red">${esc(st.error)}</div>`;
  } else if (st.result) {
    const r = st.result;
    const redCls = r.delta_red > 0 ? "red" : r.delta_red < 0 ? "green" : "";
    const yelCls = r.delta_yellow > 0 ? "yellow" : r.delta_yellow < 0 ? "green" : "";
    const affChips = (r.affected_blocks || []).map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`).join("");
    resultHtml = `<div class="v2-card ${r.ok ? "green" : "red"}">
        <strong>${r.ok ? "✓" : "✕"} ${esc(formatWhatifSummary(r, lang))}</strong>
        <div class="v2-delta-row">
          <span class="badge badge-health ${redCls}">${esc(t(lang, "whatif.delta_red", { v: signed(r.delta_red) }))}</span>
          <span class="badge badge-health ${yelCls}">${esc(t(lang, "whatif.delta_yellow", { v: signed(r.delta_yellow) }))}</span>
        </div>
      </div>
      ${renderListSection(t(lang, "whatif.new_cycles", { n: (r.new_cycles || []).length }), r.new_cycles, "red")}
      ${renderListSection(t(lang, "whatif.new_findings", { n: (r.new_findings || []).length }), r.new_findings, "red")}
      ${renderListSection(t(lang, "whatif.resolved_findings", { n: (r.resolved_findings || []).length }), r.resolved_findings, "green")}
      ${affChips ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "whatif.affected_blocks", { n: (r.affected_blocks || []).length }))}</h3><div class="chip-list">${affChips}</div></div>` : ""}
      ${renderListSection(t(lang, "whatif.affected_tests", { n: (r.affected_tests || []).length }), r.affected_tests, "")}`;
  }

  panelEl.innerHTML = `<div class="panel-header">
      <div class="panel-kicker">${esc(t(lang, "whatif.kicker"))}</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(t(lang, "whatif.title"))}</h2>
        <button id="btn-close-whatif" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
      <p class="panel-summary">${esc(t(lang, "whatif.desc"))}</p>
    </div>
    <div class="segmented panel-tabs" role="tablist">
      <button type="button" class="seg-btn${op === "move_block" ? " active" : ""}" data-whatif-op="move_block">${esc(t(lang, "whatif.op_move"))}</button>
      <button type="button" class="seg-btn${op === "add_edge" ? " active" : ""}" data-whatif-op="add_edge">${esc(t(lang, "whatif.op_edge"))}</button>
    </div>
    <form id="whatif-form" class="v2-form">
      ${fields}
      <button id="btn-whatif-run" type="submit" class="primary-btn"${st.loading ? " disabled" : ""}>${esc(t(lang, "whatif.run_btn"))}</button>
    </form>
    ${resultHtml}`;

  panelEl.querySelector("#btn-close-whatif")?.addEventListener("click", () => handlers.onCloseWhatif());
  panelEl.querySelectorAll("[data-whatif-op]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSetWhatifOp(btn.getAttribute("data-whatif-op")));
  });
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
  panelEl.querySelector("#whatif-form")?.addEventListener("submit", (ev) => {
    ev.preventDefault();
    if (op === "move_block") {
      handlers.onRunWhatif({
        op: "move_block",
        block: panelEl.querySelector("#whatif-block")?.value || "",
        to_zone: panelEl.querySelector("#whatif-to-zone")?.value || "",
      });
    } else {
      handlers.onRunWhatif({
        op: "add_edge",
        from: panelEl.querySelector("#whatif-from")?.value || "",
        to: panelEl.querySelector("#whatif-to")?.value || "",
      });
    }
  });
}

// --- 3. Split Block (/api/split) ---

export async function loadSplitProposal(appState, blockId, groups, syncView) {
  const g = Math.max(2, Math.min(4, Number(groups || 2)));
  const reqId = ++splitSeq;
  appState.splitGroups = g;
  appState.splitState = { blockId, groups: g, loading: true, error: null, notAvailable: false, report: null };
  syncView();
  const langParam = encodeURIComponent(appState.lang || "en");
  const res = await fetchV2Json(`/api/split?block=${encodeURIComponent(blockId)}&groups=${g}&lang=${langParam}`);
  if (reqId !== splitSeq) return;
  if (res.notAvailable) {
    appState.splitState = { blockId, groups: g, loading: false, error: null, notAvailable: true, report: null };
  } else if (!res.ok) {
    appState.splitState = { blockId, groups: g, loading: false, error: res.error, notAvailable: false, report: null };
  } else {
    appState.splitState = { blockId, groups: g, loading: false, error: null, notAvailable: false, report: res.data };
  }
  syncView();
}

export function renderSplitTabHtml(primary, splitState, splitGroups, lang) {
  const groups = Math.max(2, Math.min(4, Number(splitGroups || 2)));
  const st = splitState?.blockId === primary.id ? splitState : {};
  const selector = `<div class="v2-card-head">
      <span class="panel-summary">${esc(t(lang, "split.groups_label"))}</span>
      <div class="segmented" role="group">
        ${[2, 3, 4].map((n) => `<button type="button" class="seg-btn${groups === n ? " active" : ""}" data-split-groups="${n}">${n}</button>`).join("")}
      </div>
    </div>`;

  let body = "";
  if (st.loading) {
    body = `<p class="panel-summary">${esc(t(lang, "split.loading"))}</p>`;
  } else if (st.notAvailable) {
    body = renderNotReadyCard("/api/split", lang);
  } else if (st.error) {
    body = `<div class="finding-card red">${esc(st.error)}</div>`;
  } else if (st.report) {
    const rep = st.report;
    if (!rep.can_split) {
      const reasonTxt = formatSplitReason(rep, lang);
      body = `<div class="finding-card yellow"><strong>${esc(t(lang, "split.cannot"))}</strong>${reasonTxt ? `<div class="cleanup-subpath">${esc(reasonTxt)}</div>` : ""}</div>`;
    } else {
      const cards = (rep.groups || []).map((grp) => {
        const files = (grp.files || []).map((f) => `<div class="file-row"><span class="file-path">${esc(f)}</span></div>`).join("");
        return `<div class="v2-card accent">
          <div class="v2-card-head">
            <strong>${esc(grp.suggested_name || grp.id)}</strong>
            <span class="tag">${esc(t(lang, "split.group_meta", { internal: grp.internal_edges || 0, external: grp.external_edges || 0 }))}</span>
          </div>
          <div class="file-list">${files}</div>
        </div>`;
      }).join("");
      body = `<div class="tag-row"><span class="tag">${esc(t(lang, "split.summary", { files: rep.file_count || 0, cut: rep.cut_edges || 0, total: rep.total_internal_edges || 0 }))}</span></div>
        <div class="v2-list">${cards}</div>
        <button id="btn-copy-split-prompt" type="button" class="ghost-btn v2-copy-btn">${esc(t(lang, "split.copy_prompt"))}</button>`;
    }
  } else {
    body = `<button id="btn-split-calc" type="button" class="primary-btn">${esc(t(lang, "split.run_btn"))}</button>`;
  }
  return `<div class="section-block">
    <h3 class="section-title">${esc(t(lang, "split.title"))}</h3>
    <p class="panel-summary">${esc(t(lang, "split.desc"))}</p>
    ${selector}
    ${body}
  </div>`;
}

export function bindSplitTabEvents(panelEl, primary, splitState, lang, handlers) {
  panelEl.querySelectorAll("[data-split-groups]").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onLoadSplit(primary.id, Number(btn.getAttribute("data-split-groups")) || 2);
    });
  });
  panelEl.querySelector("#btn-split-calc")?.addEventListener("click", () => {
    handlers.onLoadSplit(primary.id, splitState?.groups || 2);
  });
  panelEl.querySelector("#btn-copy-split-prompt")?.addEventListener("click", () => {
    const rep = splitState?.report;
    if (!rep) return;
    const summary = (rep.groups || []).map((g) => `- ${g.suggested_name || g.id}: ${(g.files || []).join(", ")}`).join("\n");
    const prompt = lang === "en"
      ? `SPLIT BLOCK MISSION (${primary.id}):\nSplit into ${(rep.groups || []).length} cohesive blocks (cutting ${rep.cut_edges}/${rep.total_internal_edges} internal edges):\n${summary}`
      : `KLYVNINGS-UPPDRAG (${primary.id}):\nDela i ${(rep.groups || []).length} sammanhållna klossar (bryter ${rep.cut_edges}/${rep.total_internal_edges} interna kanter):\n${summary}`;
    handlers.onCopyMission(prompt);
  });
}
