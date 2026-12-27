import { esc, t } from "./i18n.js";

function healthMeta(card, lang) {
  if (card.error) return { cls: "yellow", glyph: "⚠", label: t(lang, "portfolio.health_error") };
  if (card.health === "red") return { cls: "red", glyph: "✕", label: t(lang, "health.red_n", { n: card.red_count || 0 }) };
  if (card.health === "yellow") return { cls: "yellow", glyph: "▲", label: t(lang, "health.yellow_n", { n: card.yellow_count || 0 }) };
  if (card.health === "green") return { cls: "green", glyph: "✓", label: t(lang, "health.green") };
  return { cls: "unknown", glyph: "○", label: t(lang, "portfolio.health_unknown") };
}

function normalizeFallbackProjects(data) {
  const current = data?.current_root || "";
  const list = Array.isArray(data?.projects) ? data.projects : [];
  return {
    current_root: current,
    fallback: true,
    projects: list.map((p) => ({
      name: p.name || p.root || "Projekt",
      root: p.root || "",
      is_current: Boolean(current && p.root === current),
      health: "unknown",
      red_count: 0,
      yellow_count: 0,
      block_count: 0,
      file_count: 0,
      pending_proposals: 0,
      cached: false,
      top_risk_block: null,
      active_mission: null,
      error: null,
    })),
  };
}

export async function loadPortfolioState(appState, syncView) {
  const prev = appState.portfolioState || {};
  appState.portfolioState = { loading: true, error: null, fallback: false, report: prev.report || null };
  syncView();
  try {
    const res = await fetch("/api/portfolio", { cache: "no-store" });
    if (res.status === 404) {
      const fbRes = await fetch("/api/projects", { cache: "no-store" });
      if (!fbRes.ok) throw new Error(`HTTP ${fbRes.status} /api/projects`);
      const fbData = await fbRes.json();
      appState.portfolioState = {
        loading: false,
        error: null,
        fallback: true,
        report: normalizeFallbackProjects(fbData),
      };
      syncView();
      return;
    }
    const data = await res.json().catch((err) => {
      console.warn("Portfolio JSON parse error:", err);
      return {};
    });
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    appState.portfolioState = {
      loading: false,
      error: null,
      fallback: false,
      report: {
        current_root: data.current_root || "",
        fallback: false,
        projects: Array.isArray(data.projects) ? data.projects : [],
      },
    };
  } catch (err) {
    appState.portfolioState = {
      loading: false,
      error: err.message || String(err),
      fallback: false,
      report: null,
    };
  }
  syncView();
}

export function renderPortfolioStage(containerEl, appState, handlers) {
  if (!containerEl) return;
  const lang = appState.lang || "sv";
  const st = appState.portfolioState || {};
  const report = st.report;
  const projects = report?.projects || [];

  const counts = projects.reduce(
    (acc, p) => {
      if (p.health === "red") acc.red += 1;
      else if (p.health === "yellow") acc.yellow += 1;
      else if (p.health === "green") acc.green += 1;
      else acc.unknown += 1;
      acc.proposals += Number(p.pending_proposals || 0);
      return acc;
    },
    { red: 0, yellow: 0, green: 0, unknown: 0, proposals: 0 },
  );

  const header = `<div class="lens-header portfolio-header">
    <div>
      <div class="panel-kicker">${esc(t(lang, "portfolio.kicker"))}</div>
      <h2>${esc(t(lang, "portfolio.title", { n: projects.length }))}</h2>
      <p class="panel-summary">${esc(t(lang, "portfolio.subtitle"))}</p>
    </div>
    <div class="portfolio-head-actions">
      <button id="btn-portfolio-refresh" type="button" class="ghost-btn"${st.loading ? " disabled" : ""}>${esc(t(lang, "portfolio.refresh"))}</button>
      <button id="btn-portfolio-browse" type="button" class="ghost-btn">${esc(t(lang, "portfolio.browse"))}</button>
      <button id="btn-portfolio-back" type="button" class="primary-btn portfolio-back-btn">${esc(t(lang, "portfolio.back"))}</button>
    </div>
  </div>`;

  let body = "";
  if (st.loading && !report) {
    body = `<p class="panel-summary">${esc(t(lang, "portfolio.loading"))}</p>`;
  } else if (st.error) {
    body = `<div class="finding-card red">${esc(t(lang, "portfolio.error_fetch", { msg: st.error }))}</div>`;
  } else if (!projects.length) {
    body = `<div class="lens-card"><p class="panel-summary">${esc(t(lang, "portfolio.empty"))}</p></div>`;
  } else {
    const summaryStrip = `<div class="portfolio-summary">
      <span class="tag">${esc(t(lang, "portfolio.sum_total", { n: projects.length }))}</span>
      ${counts.red ? `<span class="badge badge-health red">✕ ${esc(t(lang, "portfolio.sum_red", { n: counts.red }))}</span>` : ""}
      ${counts.yellow ? `<span class="badge badge-health yellow">▲ ${esc(t(lang, "portfolio.sum_yellow", { n: counts.yellow }))}</span>` : ""}
      ${counts.green ? `<span class="badge badge-health green">✓ ${esc(t(lang, "portfolio.sum_green", { n: counts.green }))}</span>` : ""}
      ${counts.unknown ? `<span class="badge badge-health unknown">○ ${esc(t(lang, "portfolio.sum_unknown", { n: counts.unknown }))}</span>` : ""}
      ${counts.proposals ? `<span class="badge badge-health yellow">● ${esc(t(lang, "portfolio.sum_proposals", { n: counts.proposals }))}</span>` : ""}
    </div>`;

    const fallbackBanner = st.fallback
      ? `<div class="finding-card yellow portfolio-note">${esc(t(lang, "portfolio.fallback_note"))}</div>`
      : "";

    const cards = projects
      .map((p) => {
        const hm = healthMeta(p, lang);
        const proposals = Number(p.pending_proposals || 0);
        const metricsHtml = p.cached
          ? `<div class="portfolio-metrics">
              <span class="tag">${esc(t(lang, "portfolio.metric_blocks", { n: p.block_count || 0 }))}</span>
              <span class="tag">${esc(t(lang, "portfolio.metric_files", { n: p.file_count || 0 }))}</span>
              <span class="tag${proposals > 0 ? " portfolio-alert-chip" : ""}">${esc(t(lang, "portfolio.metric_proposals", { n: proposals }))}</span>
            </div>`
          : `<div class="portfolio-metrics">
              <span class="tag">${esc(t(lang, "portfolio.health_unknown"))}</span>
              ${proposals > 0 ? `<span class="tag portfolio-alert-chip">${esc(t(lang, "portfolio.metric_proposals", { n: proposals }))}</span>` : ""}
            </div>`;
        const extraChips = [
          p.top_risk_block ? `<span class="tag portfolio-risk-chip">${esc(t(lang, "portfolio.top_risk", { block: p.top_risk_block }))}</span>` : "",
          p.active_mission ? `<span class="tag portfolio-mission-chip">${esc(t(lang, "portfolio.active_mission", { name: p.active_mission }))}</span>` : "",
        ].filter(Boolean).join("");
        const errHtml = p.error ? `<div class="finding-card yellow">${esc(p.error)}</div>` : "";
        return `<article class="portfolio-card ${hm.cls}${p.is_current ? " is-current" : ""}">
          <div class="portfolio-card-head">
            <div class="portfolio-card-title">
              <h3>${esc(p.name)}</h3>
              ${p.is_current ? `<span class="badge badge-readonly">${esc(t(lang, "portfolio.active"))}</span>` : ""}
            </div>
            <span class="badge badge-health ${hm.cls}">${esc(hm.glyph)} ${esc(hm.label)}</span>
          </div>
          <div class="portfolio-path" title="${esc(p.root)}">${esc(p.root)}</div>
          ${metricsHtml}
          ${extraChips ? `<div class="tag-row">${extraChips}</div>` : ""}
          ${errHtml}
          <div class="portfolio-card-foot">
            <button type="button" class="${p.is_current ? "ghost-btn" : "primary-btn"} portfolio-open-btn" data-portfolio-open="${esc(p.root)}"${p.is_current ? " disabled" : ""}>
              ${esc(t(lang, p.is_current ? "portfolio.open_active" : "portfolio.open_btn"))}
            </button>
          </div>
        </article>`;
      })
      .join("");

    body = `${summaryStrip}${fallbackBanner}<div class="portfolio-grid">${cards}</div>`;
  }

  containerEl.innerHTML = `<div class="lens-wrap portfolio-wrap">${header}${body}</div>`;

  containerEl.querySelector("#btn-portfolio-refresh")?.addEventListener("click", () => handlers.onRefreshPortfolio());
  containerEl.querySelector("#btn-portfolio-browse")?.addEventListener("click", () => handlers.onBrowseFolder());
  containerEl.querySelector("#btn-portfolio-back")?.addEventListener("click", () => handlers.onClosePortfolio());
  containerEl.querySelectorAll("[data-portfolio-open]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onOpenProject(btn.getAttribute("data-portfolio-open") || ""));
  });
}
