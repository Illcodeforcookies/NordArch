import { esc, t } from "./i18n.js";

function slugifyProject(name) {
  const raw = String(name || "nordarch")
    .trim()
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return raw || "nordarch";
}

function triggerDownload(url, filename) {
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.rel = "noopener";
  link.style.display = "none";
  document.body.appendChild(link);
  link.click();
  link.remove();
}

export function exportCanvasPng(canvasEl, projectName) {
  if (!canvasEl || typeof canvasEl.toDataURL !== "function") return false;
  if (!canvasEl.width || !canvasEl.height) return false;
  try {
    const dataUrl = canvasEl.toDataURL("image/png");
    if (!dataUrl || !dataUrl.startsWith("data:image/png")) return false;
    const filename = `${slugifyProject(projectName)}-stadsplan.png`;
    triggerDownload(dataUrl, filename);
    return true;
  } catch (err) {
    console.warn("NordArch PNG-export misslyckades:", err);
    return false;
  }
}

export async function exportModelSvg(theme, hideDetours, projectName) {
  const filename = `${slugifyProject(projectName)}-stadsplan.svg`;
  const params = new URLSearchParams({
    theme: theme || "dark",
    hide_detours: hideDetours ? "1" : "0",
  });
  try {
    const resp = await fetch(`/api/export.svg?${params.toString()}`);
    if (!resp.ok) {
      let message = `HTTP ${resp.status}`;
      try {
        const errText = (await resp.text()).trim();
        if (errText) message = errText;
      } catch (readErr) {
        console.warn("NordArch SVG-felsvar kunde inte läsas:", readErr);
      }
      return { ok: false, filename, error: message };
    }
    const svgText = await resp.text();
    const blob = new Blob([svgText], { type: "image/svg+xml;charset=utf-8" });
    const blobUrl = URL.createObjectURL(blob);
    try {
      triggerDownload(blobUrl, filename);
    } finally {
      setTimeout(() => URL.revokeObjectURL(blobUrl), 1000);
    }
    return { ok: true, filename, error: null };
  } catch (err) {
    console.warn("NordArch SVG-export misslyckades:", err);
    return { ok: false, filename, error: err?.message || String(err) };
  }
}

function signedDelta(val) {
  const n = Number(val || 0);
  return n > 0 ? `+${n}` : String(n);
}

function deltaBadgeClass(val, goodWhenNegative = true) {
  const n = Number(val || 0);
  if (!goodWhenNegative || n === 0) return "tag";
  return n < 0 ? "badge badge-health green" : "badge badge-health red";
}

function buildTrendChartSvg(points, lang) {
  if (!points.length) return "";
  const w = 300;
  const h = 112;
  const padL = 24;
  const padR = 12;
  const padT = 12;
  const padB = 22;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;

  const maxVal = Math.max(
    1,
    ...points.map((p) => Math.max(p.red_count || 0, p.yellow_count || 0, p.cycle_count || 0))
  );
  const xFor = (i) =>
    points.length === 1 ? padL + plotW * 0.5 : padL + (plotW * i) / (points.length - 1);
  const yFor = (val) => padT + plotH - (plotH * Math.max(0, Number(val || 0))) / maxVal;

  const series = [
    { key: "red_count", stroke: "var(--red)", label: t(lang, "trend.series.red") },
    { key: "yellow_count", stroke: "var(--yellow)", label: t(lang, "trend.series.yellow") },
    { key: "cycle_count", stroke: "var(--accent)", label: t(lang, "trend.series.cycles") },
  ];

  const gridLines = [0, 0.5, 1]
    .map((ratio) => {
      const y = (padT + plotH * ratio).toFixed(1);
      return `<line x1="${padL}" y1="${y}" x2="${w - padR}" y2="${y}" stroke="var(--border)" stroke-width="1" stroke-dasharray="3 3"/>`;
    })
    .join("");

  const pathsHtml = series
    .map((s) => {
      const pts = points.map((p, idx) => `${xFor(idx).toFixed(1)},${yFor(p[s.key]).toFixed(1)}`);
      const line =
        points.length > 1
          ? `<polyline fill="none" stroke="${s.stroke}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" points="${pts.join(" ")}"/>`
          : "";
      const dots = points
        .map((p, idx) => {
          const cx = xFor(idx).toFixed(1);
          const cy = yFor(p[s.key]).toFixed(1);
          const tip = esc(`${p.date} ${p.short_commit} · ${s.label}: ${p[s.key]}`);
          return `<circle cx="${cx}" cy="${cy}" r="3.2" fill="${s.stroke}"><title>${tip}</title></circle>`;
        })
        .join("");
      return `${line}${dots}`;
    })
    .join("");

  const firstDate = esc(points[0]?.date || "");
  const lastDate = esc(points[points.length - 1]?.date || "");
  const legendHtml = series
    .map(
      (s) =>
        `<span style="display:inline-flex;align-items:center;gap:4px;font-size:11px;color:var(--text-muted);"><span style="width:8px;height:8px;border-radius:999px;background:${s.stroke};display:inline-block;"></span>${esc(s.label)}</span>`
    )
    .join("");

  return `<div style="background:var(--surface-alt);border:1px solid var(--border);border-radius:8px;padding:8px;">
    <svg viewBox="0 0 ${w} ${h}" width="100%" height="${h}" role="img" aria-label="${esc(t(lang, "trend.chart_aria"))}">
      ${gridLines}
      <text x="${padL - 4}" y="${padT + 4}" fill="var(--text-muted)" font-size="9.5" text-anchor="end">${maxVal}</text>
      <text x="${padL - 4}" y="${padT + plotH + 3}" fill="var(--text-muted)" font-size="9.5" text-anchor="end">0</text>
      ${pathsHtml}
      <text x="${padL}" y="${h - 5}" fill="var(--text-muted)" font-size="9.5" text-anchor="start">${firstDate}</text>
      ${points.length > 1 ? `<text x="${w - padR}" y="${h - 5}" fill="var(--text-muted)" font-size="9.5" text-anchor="end">${lastDate}</text>` : ""}
    </svg>
    <div style="display:flex;gap:12px;justify-content:center;margin-top:4px;flex-wrap:wrap;">${legendHtml}</div>
  </div>`;
}

export function renderTrendPanel(panelEl, trendState, lang, handlers = {}) {
  if (!panelEl) return;
  const state = trendState || {};
  const report = state.report || null;
  const points = report?.points || [];
  const count = points.length;

  const title = t(lang, "trend.title");
  const kicker = t(lang, "trend.kicker");
  const backLabel = t(lang, "panel.back");
  const refreshLabel = t(lang, "trend.refresh");

  let bodyHtml = "";
  if (state.loading) {
    bodyHtml = `<div class="section-block"><p class="panel-summary">${esc(t(lang, "trend.loading"))}</p></div>`;
  } else if (state.error) {
    bodyHtml = `<div class="section-block"><div class="finding-card red">${esc(state.error)}</div></div>`;
  } else if (!report || !points.length) {
    bodyHtml = `<div class="section-block"><p class="panel-summary">${esc(t(lang, "trend.empty"))}</p></div>`;
  } else {
    const deltaCards = [
      { label: t(lang, "trend.delta.red"), val: report.delta_red, cls: deltaBadgeClass(report.delta_red, true) },
      { label: t(lang, "trend.delta.yellow"), val: report.delta_yellow, cls: deltaBadgeClass(report.delta_yellow, true) },
      { label: t(lang, "trend.delta.cycles"), val: report.delta_cycles, cls: deltaBadgeClass(report.delta_cycles, true) },
      { label: t(lang, "trend.delta.files"), val: report.delta_files, cls: deltaBadgeClass(report.delta_files, false) },
    ]
      .map(
        (d) =>
          `<div style="display:flex;align-items:center;justify-content:space-between;gap:6px;padding:6px 8px;border:1px solid var(--border);border-radius:7px;background:var(--surface-alt);">
            <span style="font-size:11px;color:var(--text-muted);">${esc(d.label)}</span>
            <span class="${d.cls}">${esc(signedDelta(d.val))}</span>
          </div>`
      )
      .join("");

    const commitRows = [...points]
      .reverse()
      .map((p) => {
        const healthCls = p.red_count > 0 ? "red" : p.yellow_count > 0 ? "yellow" : "green";
        const stats = t(lang, "trend.commit_stats", {
          files: p.file_count,
          red: p.red_count,
          yellow: p.yellow_count,
          cycles: p.cycle_count,
        });
        return `<div class="finding-card ${healthCls}" style="display:flex;flex-direction:column;gap:3px;">
          <div class="panel-title-row">
            <strong>${esc(p.date)}</strong>
            <span class="tag">${esc(p.short_commit)}</span>
          </div>
          <div style="font-size:12px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;" title="${esc(p.subject)}">${esc(p.subject || "-")}</div>
          <div class="panel-summary" style="margin:0;">${esc(stats)}</div>
        </div>`;
      })
      .join("");

    bodyHtml = `
      <div class="section-block">
        <h3 class="section-title">${esc(t(lang, "trend.deltas_title"))}</h3>
        <div style="display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px;">${deltaCards}</div>
      </div>
      <div class="section-block">
        <h3 class="section-title">${esc(t(lang, "trend.chart_title"))}</h3>
        ${buildTrendChartSvg(points, lang)}
      </div>
      <div class="section-block">
        <h3 class="section-title">${esc(t(lang, "trend.commits_title", { n: count }))}</h3>
        ${commitRows}
      </div>
    `;
  }

  panelEl.innerHTML = `
    <div class="panel-header">
      <div class="panel-kicker">${esc(kicker)}</div>
      <div class="panel-title-row">
        <h2 class="panel-title">${esc(title)}</h2>
        <div style="display:inline-flex;gap:4px;">
          <button id="btn-refresh-trend" type="button"${state.loading ? " disabled" : ""}>${esc(refreshLabel)}</button>
          <button id="btn-close-trend" type="button">${esc(backLabel)}</button>
        </div>
      </div>
      <p class="panel-summary">${esc(t(lang, "trend.desc"))}</p>
    </div>
    ${bodyHtml}
  `;

  panelEl.querySelector("#btn-close-trend")?.addEventListener("click", () => {
    if (typeof handlers.onCloseTrend === "function") handlers.onCloseTrend();
  });
  panelEl.querySelector("#btn-refresh-trend")?.addEventListener("click", () => {
    if (typeof handlers.onRefreshTrend === "function") handlers.onRefreshTrend();
  });
}
