import { esc, t } from "./i18n.js";

let heatReqSeq = 0;

function samePair(a, b) {
  if (!a || !b) return false;
  return (
    (a.block_a === b.block_a && a.block_b === b.block_b) ||
    (a.block_a === b.block_b && a.block_b === b.block_a)
  );
}

function buildCouplingPrompt(project, entry, days, lang = "sv") {
  const isEn = lang === "en";
  const fa = (entry.files_a || []).map((p) => `- ${p}`).join("\n");
  const fb = (entry.files_b || []).map((p) => `- ${p}`).join("\n");
  if (isEn) {
    return [
      `Goal: Investigate the hidden Git coupling ${entry.block_a} <-> ${entry.block_b} in ${project} (${days}d window).`,
      `Evidence: Changed together in ${entry.shared_commits} commits (${entry.confidence_pct}% confidence, ${entry.jaccard_pct}% Jaccard) with NO direct code edge.`,
      entry.files_a?.length ? `\nFiles in ${entry.block_a}:\n${fa}` : "",
      entry.files_b?.length ? `\nFiles in ${entry.block_b}:\n${fb}` : "",
      `\nRule: Read the listed files before proposing changes. Decide whether these blocks share an implicit contract/schema that should be unified, extracted to a shared foundation block, or documented. Run tests and verify with \`nordarch check --strict\` and \`nordarch heat --days ${days}\`.`,
    ]
      .filter(Boolean)
      .join("\n");
  }
  return [
    `Mål: Undersök den dolda Git-kopplingen ${entry.block_a} <-> ${entry.block_b} i ${project} (${days}d-fönster).`,
    `Bevis: Ändrades tillsammans i ${entry.shared_commits} commits (${entry.confidence_pct}% följs, ${entry.jaccard_pct}% Jaccard) UTAN direkt kodpil.`,
    entry.files_a?.length ? `\nFiler i ${entry.block_a}:\n${fa}` : "",
    entry.files_b?.length ? `\nFiler i ${entry.block_b}:\n${fb}` : "",
    `\nRegel: Läs filerna före ändring. Avgör om klossarna delar ett implicit kontrakt/schema som bör slås ihop, brytas ut till Grundplattan eller dokumenteras. Kör testerna och verifiera med \`nordarch check --strict\` samt \`nordarch heat --days ${days}\`.`,
  ]
    .filter(Boolean)
    .join("\n");
}

export async function loadHeatState(appState, syncView) {
  const days = appState.heatDays === 90 ? 90 : 30;
  const reqId = ++heatReqSeq;
  const prevReport = appState.heatState?.report || null;
  appState.heatState = {
    loading: true,
    error: null,
    available: true,
    reasonCode: null,
    reason: null,
    report: prevReport && prevReport.window_days === days ? prevReport : null,
  };
  syncView();
  try {
    const res = await fetch(`/api/heat?days=${encodeURIComponent(String(days))}`, { cache: "no-store" });
    const data = await res.json().catch(() => ({}));
    if (reqId !== heatReqSeq) return;
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    if (data.available === false) {
      appState.selectedHeatPair = null;
      appState.heatState = {
        loading: false,
        error: null,
        available: false,
        reasonCode: data.reason_code || null,
        reason: data.reason || "",
        report: null,
      };
    } else {
      const report = data.report || null;
      const stillExists =
        appState.selectedHeatPair &&
        (report?.hidden_couplings || []).some((c) => samePair(c, appState.selectedHeatPair));
      if (!stillExists) appState.selectedHeatPair = null;
      appState.heatState = {
        loading: false,
        error: null,
        available: true,
        reasonCode: null,
        reason: null,
        report,
      };
    }
  } catch (err) {
    if (reqId !== heatReqSeq) return;
    appState.selectedHeatPair = null;
    appState.heatState = {
      loading: false,
      error: err.message,
      available: false,
      reasonCode: null,
      reason: null,
      report: null,
    };
  }
  syncView();
}

function bindHeatChrome(panelEl, handlers) {
  panelEl.querySelector("#btn-close-heat")?.addEventListener("click", () => handlers.onCloseHeat());
  panelEl.querySelector("#btn-refresh-heat")?.addEventListener("click", () => handlers.onRefreshHeat());
  panelEl.querySelectorAll("[data-heat-days]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const days = Number(btn.getAttribute("data-heat-days")) === 90 ? 90 : 30;
      handlers.onSetHeatDays(days);
    });
  });
}

export function renderHeatPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const days = appState.heatDays === 90 ? 90 : 30;
  const { loading = false, error = null, available = true, reasonCode = null, reason = null, report = null } =
    appState.heatState || {};
  const project = report?.project || appState.model?.project || "NordArch";
  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "heat.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title heat-title-nowrap">${esc(t(lang, "heat.title", { days }))}</h2>
      <div class="cleanup-head-btns">
        <button id="btn-refresh-heat" type="button" class="ghost-btn"${loading ? " disabled" : ""}>${esc(t(lang, "heat.refresh"))}</button>
        <button id="btn-close-heat" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
    </div>
    <p class="panel-summary">${esc(t(lang, "heat.desc"))}</p>
  </div>`;

  if (loading && !report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "heat.loading"))}</p>`;
    bindHeatChrome(panelEl, handlers);
    return;
  }
  if (error) {
    panelEl.innerHTML = `${header}<div class="finding-card red">${esc(error)}</div>`;
    bindHeatChrome(panelEl, handlers);
    return;
  }
  if (!available) {
    const desc = reasonCode === "no_git_repo" ? t(lang, "heat.unavailable_desc") : (reason || t(lang, "heat.unavailable_desc"));
    panelEl.innerHTML = `${header}<div class="finding-card yellow"><strong>${esc(t(lang, "heat.unavailable_title"))}</strong><div class="cleanup-subpath">${esc(desc)}</div></div>`;
    bindHeatChrome(panelEl, handlers);
    return;
  }
  if (!report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "heat.empty", { days }))}</p>`;
    bindHeatChrome(panelEl, handlers);
    return;
  }

  const hiddenCount = (report.hidden_couplings || []).length;
  const hiddenLabel = hiddenCount === 1
    ? t(lang, "heat.sum_hidden_one")
    : t(lang, "heat.sum_hidden_many", { n: hiddenCount });
  const bulkCount = report.skipped_bulk_commits || 0;
  const bulkChip = bulkCount > 0
    ? `<span class="tag">${esc(bulkCount === 1 ? t(lang, "heat.sum_bulk_one") : t(lang, "heat.sum_bulk_many", { n: bulkCount }))}</span>`
    : "";
  const locale = lang === "en" ? "en-US" : "sv-SE";
  const fmtNum = (n) => Number(n || 0).toLocaleString(locale);
  const summaryHtml = `<div class="section-block">
    <div class="cleanup-summary-row">
      <span class="tag">${esc(t(lang, "heat.sum_commits", { n: fmtNum(report.analyzed_commits) }))}</span>
      <span class="tag">${esc(t(lang, "heat.sum_hot", { n: fmtNum(report.hot_block_count) }))}</span>
      <span class="tag">${esc(hiddenLabel)}</span>
      ${bulkChip}
    </div>
  </div>`;
  const formattedLimit = fmtNum(report.commit_limit || 2000);
  const capNoticeHtml = report.commit_limit_reached
    ? `<div class="heat-cap-note" role="status">ⓘ ${esc(t(lang, "heat.cap_notice", { n: formattedLimit }))}</div>`
    : "";

  if ((report.blocks || []).length === 0 && (report.hidden_couplings || []).length === 0) {
    const try90 = days === 30
      ? `<button type="button" class="ghost-btn" data-heat-days="90">${esc(t(lang, "heat.try_90d"))}</button>`
      : "";
    panelEl.innerHTML = `${header}${summaryHtml}${capNoticeHtml}<div class="finding-card green">${esc(t(lang, "heat.empty", { days }))} ${try90}</div>`;
    bindHeatChrome(panelEl, handlers);
    return;
  }

  const couplings = report.hidden_couplings || [];
  const couplingsHtml = couplings.length
    ? couplings
        .map((c, idx) => {
          const active = samePair(appState.selectedHeatPair, c);
          const fa = (c.files_a || []).slice(0, 2).map((p) => esc(p)).join(", ");
          const fb = (c.files_b || []).slice(0, 2).map((p) => esc(p)).join(", ");
          const last = c.last_shared_date
            ? ` · ${esc(t(lang, "heat.pair_last", { date: c.last_shared_date }))}`
            : "";
          return `<div class="heat-card is-clickable${active ? " is-selected" : ""}" role="button" tabindex="0" data-pair-idx="${idx}">
            <div class="heat-pair-row">
              <strong>${esc(c.block_a)} ⇄ ${esc(c.block_b)}</strong>
              <span class="tag">${esc(t(lang, "heat.pair_shared", { n: c.shared_commits }))}</span>
            </div>
            <div class="cleanup-subpath">${esc(t(lang, "heat.pair_conf", { c: c.confidence_pct, j: c.jaccard_pct }))}${last}</div>
            ${fa ? `<div class="cleanup-subpath">${esc(c.block_a)}: ${fa}</div>` : ""}
            ${fb ? `<div class="cleanup-subpath">${esc(c.block_b)}: ${fb}</div>` : ""}
            <div class="cleanup-card-foot">
              <div class="chip-list">
                <button type="button" class="link-chip" data-jump="${esc(c.block_a)}">${esc(c.block_a)}</button>
                <button type="button" class="link-chip" data-jump="${esc(c.block_b)}">${esc(c.block_b)}</button>
              </div>
              <button type="button" class="ghost-btn btn-heat-prompt" data-pair-idx="${idx}">${esc(t(lang, "heat.copy_prompt"))}</button>
            </div>
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "heat.couplings_empty"))}</p>`;

  const blocksHtml = (report.blocks || []).length
    ? (report.blocks || [])
        .map((b) => {
          const hotFiles = (b.hot_files || [])
            .slice(0, 2)
            .map((f) => `<div class="cleanup-subpath">${esc(f.path)} (${f.commits}c)</div>`)
            .join("");
          const last = b.last_commit_date
            ? ` · ${esc(t(lang, "heat.last_date", { date: b.last_commit_date }))}`
            : "";
          return `<div class="heat-card">
            <div class="heat-pair-row">
              <button type="button" class="link-chip" data-jump="${esc(b.block_id)}">${esc(b.block_id)}</button>
              <span class="tag">${esc(t(lang, "heat.block_meta", { commits: fmtNum(b.commits), add: fmtNum(b.lines_added), del: fmtNum(b.lines_deleted), pct: b.heat_pct }))}</span>
            </div>
            <div class="heat-bar-track"><div class="heat-bar-fill lvl-${b.heat_level}" style="width:${Math.max(4, b.heat_pct)}%"></div></div>
            <div class="cleanup-subpath">${esc(b.zone_id)}${last}</div>
            ${hotFiles}
          </div>`;
        })
        .join("")
    : `<p class="panel-summary">${esc(t(lang, "heat.blocks_empty"))}</p>`;

  panelEl.innerHTML = `${header}${summaryHtml}${capNoticeHtml}
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "heat.couplings_title", { n: couplings.length }))}</h3>
      ${couplingsHtml}
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "heat.blocks_title", { n: (report.blocks || []).length }))}</h3>
      ${blocksHtml}
    </div>`;

  bindHeatChrome(panelEl, handlers);
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      handlers.onSelectBlock(btn.getAttribute("data-jump"));
    });
  });
  panelEl.querySelectorAll(".btn-heat-prompt").forEach((btn) => {
    btn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      const idx = Number(btn.getAttribute("data-pair-idx"));
      const entry = couplings[idx];
      if (!entry) return;
      handlers.onCopyMission(buildCouplingPrompt(project, entry, report.window_days, lang));
    });
  });
  panelEl.querySelectorAll(".heat-card[data-pair-idx]").forEach((card) => {
    const activate = () => {
      const idx = Number(card.getAttribute("data-pair-idx"));
      const entry = couplings[idx];
      if (!entry) return;
      const toggleOff = samePair(appState.selectedHeatPair, entry);
      handlers.onSelectHeatPair(toggleOff ? null : entry.block_a, toggleOff ? null : entry.block_b);
    };
    card.addEventListener("click", activate);
    card.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter" || ev.key === " ") {
        ev.preventDefault();
        activate();
      }
    });
  });
}
