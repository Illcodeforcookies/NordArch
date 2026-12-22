import { esc, t } from "./i18n.js";

let hotspotsReqSeq = 0;

function normalizeLevel(raw) {
  return raw === "high" || raw === "medium" ? raw : "low";
}

function levelGlyph(level) {
  return level === "high" ? "▲" : level === "medium" ? "◆" : "●";
}

function isCombinedMode(report) {
  return report?.scoring_mode === "combined";
}

function reasonLabel(reason, lang) {
  const known = new Set([
    "high_heat",
    "wide_blast_radius",
    "large_block",
    "near_line_limit",
    "no_tests",
    "weak_test_coverage",
    "has_findings",
  ]);
  const key = String(reason || "").trim();
  if (known.has(key)) return t(lang, `hotspots.reason_${key}`);
  return key;
}

export async function loadHotspotsState(appState, syncView) {
  const days = appState.hotspotsDays === 90 ? 90 : 30;
  const startProject = appState.model?.project || "";
  const reqId = ++hotspotsReqSeq;
  const prev = appState.hotspotsState || {};
  appState.hotspotsState = {
    loading: true,
    error: null,
    report:
      prev.report && prev.report.window_days === days && prev.report.project === startProject
        ? prev.report
        : null,
  };
  syncView();
  try {
    const res = await fetch(`/api/hotspots?days=${days}&limit=50`, { cache: "no-store" });
    const data = await res.json().catch(() => ({}));
    if (reqId !== hotspotsReqSeq || (appState.model?.project || "") !== startProject) return;
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    appState.hotspotsState = {
      loading: false,
      error: null,
      report: data.report || null,
    };
  } catch (err) {
    if (reqId !== hotspotsReqSeq || (appState.model?.project || "") !== startProject) return;
    appState.hotspotsState = {
      loading: false,
      error: err.message,
      report: null,
    };
  }
  syncView();
}

function buildHotspotMissionPrompt(project, entry, rank, report, lang = "sv") {
  if (!entry) return "";
  const isEn = lang === "en";
  const days = report?.window_days === 90 ? 90 : 30;
  const score = Math.round(Number(entry.risk_score ?? 0));
  const level = normalizeLevel(entry.risk_level);
  const levelText = t(lang, `hotspots.level_${level}`);
  const commits = Number(entry.commits ?? 0);
  const churn = Number(entry.churn_lines ?? 0);
  const blastCount = Number(entry.blast_blocks ?? 0);
  const linesCount = Number(entry.total_lines ?? 0);
  const nearLimit = Number(entry.near_limit_files ?? 0);
  const testCount = Number(entry.test_file_count ?? 0);
  const redCount = Number(entry.red_findings ?? 0);
  const yellowCount = Number(entry.yellow_findings ?? 0);
  const reasons = Array.isArray(entry.reasons) ? entry.reasons : [];

  const header = isEn
    ? `HOTSPOT HARDENING MISSION (${project}) — #${rank} ${entry.block_id} (${levelText}, ${score}/100, ${days}d)`
    : `RISKRADAR-UPPDRAG (${project}) — #${rank} ${entry.block_id} (${levelText}, ${score}/100, ${days}d)`;

  const factorLines = [];
  if (reasons.includes("high_heat") || commits > 0) {
    const churnPart = churn > 0
      ? (isEn ? `, ${churn} churn lines` : `, ${churn} ändrade rader`)
      : "";
    factorLines.push(
      isEn
        ? `- Change heat: ${commits} commits in ${days}d${churnPart}.`
        : `- Ändringshetta: ${commits} commits senaste ${days}d${churnPart}.`
    );
  }
  if (reasons.includes("wide_blast_radius") || blastCount > 0) {
    factorLines.push(
      isEn
        ? `- Blast radius: ${blastCount} dependent blocks.`
        : `- Sprängradie: ${blastCount} beroende klossar.`
    );
  }
  if (reasons.includes("large_block") || reasons.includes("near_line_limit") || linesCount > 0) {
    const nearPart = nearLimit > 0
      ? (isEn ? ` (${nearLimit} files near line limit)` : ` (${nearLimit} filer nära radgränsen)`)
      : "";
    factorLines.push(
      isEn
        ? `- Size: ${linesCount} total lines${nearPart}.`
        : `- Storlek: ${linesCount} totala rader${nearPart}.`
    );
  }
  if (reasons.includes("no_tests") || reasons.includes("weak_test_coverage")) {
    factorLines.push(
      testCount === 0
        ? (isEn ? "- Tests: 0 matching test files found." : "- Tester: 0 matchande testfiler hittades.")
        : (isEn
            ? `- Tests: weak coverage (${testCount} matching test files).`
            : `- Tester: svag täckning (${testCount} matchande testfiler).`)
    );
  }
  if (reasons.includes("has_findings") || redCount > 0 || yellowCount > 0) {
    factorLines.push(
      isEn
        ? `- Findings: ${redCount} red, ${yellowCount} yellow.`
        : `- Fynd: ${redCount} röda, ${yellowCount} gula.`
    );
  }

  const lines = [header];
  if (factorLines.length > 0) {
    lines.push(isEn ? "\nObserved risk factors:" : "\nIdentifierade riskfaktorer:");
    lines.push(...factorLines);
  }
  lines.push(
    isEn
      ? `\nRule: Read the block's files before editing. Add targeted tests for critical behavior and split responsibilities if any file is near the line limit. Verify with \`nordarch check --strict\` and \`nordarch hotspots --days ${days}\`.`
      : `\nRegel: Läs klossens filer före redigering. Lägg till riktade tester för kritiskt beteende och bryt ut ansvar om någon fil närmar sig radgränsen. Verifiera med \`nordarch check --strict\` samt \`nordarch hotspots --days ${days}\`.`
  );
  return lines.join("\n");
}

function bindHotspotsChrome(panelEl, handlers) {
  panelEl.querySelector("#btn-close-hotspots")?.addEventListener("click", () => handlers.onCloseHotspots());
  panelEl.querySelector("#btn-refresh-hotspots")?.addEventListener("click", () => handlers.onRefreshHotspots());
  panelEl.querySelectorAll("[data-hotspots-days]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const nextDays = Number(btn.getAttribute("data-hotspots-days")) === 90 ? 90 : 30;
      handlers.onSetHotspotsDays(nextDays);
    });
  });
  panelEl.querySelector("#btn-hotspots-toggle-all")?.addEventListener("click", () => handlers.onToggleHotspotsAll());
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.getAttribute("data-jump");
      if (target) handlers.onSelectBlock(target);
    });
  });
}

function renderSummaryRow(report, blocks, lang, fmtNum) {
  const combined = isCombinedMode(report);
  const modeKey = combined
    ? "hotspots.mode_combined"
    : report?.git_available
      ? "hotspots.mode_structural_empty"
      : "hotspots.mode_structural";
  const highCount = Number(report.high_risk_count ?? 0);
  const mediumCount = Number(report.medium_risk_count ?? 0);
  const scoredCount = Number(report.total_scored_blocks ?? blocks.length);
  const commitsCount = report.analyzed_commits;

  const chips = [
    `<span class="tag hotspots-chip-high">${esc(t(lang, "hotspots.sum_high", { n: fmtNum(highCount) }))}</span>`,
    `<span class="tag hotspots-chip-medium">${esc(t(lang, "hotspots.sum_medium", { n: fmtNum(mediumCount) }))}</span>`,
    `<span class="tag">${esc(t(lang, "hotspots.sum_scored", { n: fmtNum(scoredCount) }))}</span>`,
  ];
  if (combined && typeof commitsCount === "number") {
    chips.push(`<span class="tag">${esc(t(lang, "hotspots.sum_commits", { n: fmtNum(commitsCount) }))}</span>`);
  }
  return `<div class="hotspots-mode-row"><span class="tag hotspots-mode-chip">${esc(t(lang, modeKey))}</span></div>
    <div class="hotspots-chips">${chips.join("")}</div>`;
}

function renderHotspotCard(entry, idx, lang, fmtNum) {
  const rank = idx + 1;
  const level = normalizeLevel(entry.risk_level);
  const score = Math.max(0, Math.min(100, Math.round(Number(entry.risk_score ?? 0))));
  const barWidth = score > 0 ? Math.max(4, score) : 0;
  const commits = Number(entry.commits ?? 0);
  const blast = Number(entry.blast_blocks ?? 0);
  const lines = Number(entry.total_lines ?? 0);
  const tests = Number(entry.test_file_count ?? 0);
  const reasons = Array.isArray(entry.reasons) ? entry.reasons : [];
  const reasonsHtml = reasons.length
    ? `<div class="hotspots-reasons">${reasons.map((r) => `<span class="tag hotspots-reason-chip">${esc(reasonLabel(r, lang))}</span>`).join("")}</div>`
    : "";

  return `<div class="hotspots-card ${level}">
    <div class="hotspots-card-head">
      <span class="hotspots-rank">#${esc(String(rank))}</span>
      <button type="button" class="link-chip" data-jump="${esc(entry.block_id || "")}">${esc(entry.block_id || "")}</button>
      <span class="hotspots-score-badge ${level}">${esc(levelGlyph(level))} ${esc(t(lang, `hotspots.level_${level}`))} · ${esc(t(lang, "hotspots.metric_score", { score: fmtNum(score) }))}</span>
    </div>
    <div class="hotspots-bar-track" aria-hidden="true">
      <div class="hotspots-bar-fill ${level}" style="width:${barWidth}%"></div>
    </div>
    <div class="hotspots-metrics">
      <div class="hotspots-metric" title="${esc(t(lang, "hotspots.metric_commits_title"))}"><span class="hotspots-metric-label">${esc(t(lang, "hotspots.metric_commits"))}</span><span class="hotspots-metric-val">${esc(fmtNum(commits))}</span></div>
      <div class="hotspots-metric" title="${esc(t(lang, "hotspots.metric_blast_title"))}"><span class="hotspots-metric-label">${esc(t(lang, "hotspots.metric_blast"))}</span><span class="hotspots-metric-val">${esc(fmtNum(blast))}</span></div>
      <div class="hotspots-metric" title="${esc(t(lang, "hotspots.metric_lines_title"))}"><span class="hotspots-metric-label">${esc(t(lang, "hotspots.metric_lines"))}</span><span class="hotspots-metric-val">${esc(fmtNum(lines))}</span></div>
      <div class="hotspots-metric" title="${esc(t(lang, "hotspots.metric_tests_title"))}"><span class="hotspots-metric-label">${esc(t(lang, "hotspots.metric_tests"))}</span><span class="hotspots-metric-val">${esc(fmtNum(tests))}</span></div>
    </div>
    ${reasonsHtml}
    <button type="button" class="ghost-btn hotspots-prompt-btn" data-hotspot-idx="${idx}">${esc(t(lang, "hotspots.copy_prompt"))}</button>
  </div>`;
}

export function renderHotspotsPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const days = appState.hotspotsDays === 90 ? 90 : 30;
  const showAll = Boolean(appState.hotspotsShowAll);
  const { loading = false, error = null, report = null } = appState.hotspotsState || {};
  const project = report?.project || appState.model?.project || "NordArch";
  const locale = lang === "en" ? "en-US" : "sv-SE";
  const fmtNum = (n) => Number(n || 0).toLocaleString(locale);

  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "hotspots.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(t(lang, "hotspots.title"))}</h2>
      <div class="hotspots-head-btns">
        <button id="btn-refresh-hotspots" type="button" class="ghost-btn"${loading ? " disabled" : ""}>${esc(t(lang, "hotspots.refresh"))}</button>
        <button id="btn-close-hotspots" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
    </div>
    <p class="panel-summary">${esc(t(lang, "hotspots.desc"))}</p>
    <div class="hotspots-controls">
      <div class="segmented heat-window-group" role="group" aria-label="${esc(t(lang, "hotspots.window_aria"))}">
        <button type="button" class="seg-btn${days === 30 ? " active" : ""}" data-hotspots-days="30"${loading ? " disabled" : ""}>30d</button>
        <button type="button" class="seg-btn${days === 90 ? " active" : ""}" data-hotspots-days="90"${loading ? " disabled" : ""}>90d</button>
      </div>
    </div>
  </div>`;

  if (loading && !report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "hotspots.loading"))}</p>`;
    return bindHotspotsChrome(panelEl, handlers);
  }
  if (error) {
    panelEl.innerHTML = `${header}<div class="finding-card red"><strong>${esc(t(lang, "hotspots.error_title"))}</strong><div class="cleanup-subpath">${esc(error)}</div></div>`;
    return bindHotspotsChrome(panelEl, handlers);
  }

  const allBlocks = Array.isArray(report?.blocks) ? report.blocks : [];
  if (!report || allBlocks.length === 0) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "hotspots.empty"))}</p>`;
    return bindHotspotsChrome(panelEl, handlers);
  }

  const totalScored = Number(report.total_scored_blocks ?? allBlocks.length);
  const visibleBlocks = showAll ? allBlocks : allBlocks.slice(0, 5);
  const canToggle = allBlocks.length > 5;
  const hiddenNoteHtml = !showAll && totalScored > visibleBlocks.length
    ? `<span class="cleanup-subpath">${esc(t(lang, "hotspots.hidden_more", { total: fmtNum(totalScored) }))}</span>`
    : showAll && totalScored > visibleBlocks.length
      ? `<span class="cleanup-subpath">${esc(t(lang, "hotspots.hidden_more_cap", { shown: fmtNum(visibleBlocks.length), total: fmtNum(totalScored) }))}</span>`
      : "";
  const toggleBtnHtml = canToggle
    ? `<button id="btn-hotspots-toggle-all" type="button" class="ghost-btn">${esc(showAll ? t(lang, "hotspots.show_top") : t(lang, "hotspots.show_all", { n: fmtNum(allBlocks.length) }))}</button>`
    : "";
  const moreRowHtml = hiddenNoteHtml || toggleBtnHtml
    ? `<div class="hotspots-more-row">${hiddenNoteHtml}${toggleBtnHtml}</div>`
    : "";

  const summaryHtml = renderSummaryRow(report, allBlocks, lang, fmtNum);
  const cardsHtml = visibleBlocks.map((entry, idx) => renderHotspotCard(entry, idx, lang, fmtNum)).join("");

  panelEl.innerHTML = `${header}${summaryHtml}<div class="hotspots-list">${cardsHtml}</div>${moreRowHtml}`;
  bindHotspotsChrome(panelEl, handlers);
  panelEl.querySelectorAll(".hotspots-prompt-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = Number(btn.getAttribute("data-hotspot-idx"));
      const entry = visibleBlocks[idx];
      if (!entry) return;
      const prompt = buildHotspotMissionPrompt(project, entry, idx + 1, report, lang);
      if (prompt) handlers.onCopyMission(prompt);
    });
  });
}
