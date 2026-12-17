import { normalizeTheme } from "./i18n.js";

const CANVAS_THEMES = {
  dark: {
    green: { border: "#2ea062", fill: "#1f1f26", accent: "#86efac", badgeBg: "#0f291c" },
    yellow: { border: "#d99a26", fill: "#231e14", accent: "#fde68a", badgeBg: "#2c2009" },
    red: { border: "#e5536b", fill: "#25171c", accent: "#fda4af", badgeBg: "#2f1119" },
    zoneFill: "#17171b",
    zoneStroke: "#2a2a33",
    busFill: "#1b1829",
    busStroke: "#5b4a99",
    busTopLine: "#a78bfa",
    sysBusFill: "#1b1829",
    text: "#f4f4f6",
    textMuted: "#a1a1aa",
    textSubtle: "#7c7c88",
    edge: "#71717a",
    edgeMuted: "#52525b",
    edgeFocus: "#a78bfa",
    pillBg: "#17171b",
    pillText: "#f4f4f6",
    cardBorder: "#32323d",
    hoverStroke: "#71717a",
    selectedStroke: "#a78bfa",
    portBg: "#231d38",
    portBorder: "#5b4a99",
    portText: "#ddd6fe",
    chipBg: "#272730",
    chipBorder: "#3f3f4d",
    chipText: "#d4d4d8",
    ghostFill: "rgba(161, 161, 170, 0.12)",
    ghostStroke: "#a1a1aa",
    addedBg: "#2b2247",
    addedText: "#c4b5fd",
  },
  nordic_pine: {
    green: { border: "#3ea674", fill: "#1c2520", accent: "#86e0b3", badgeBg: "#102a1d" },
    yellow: { border: "#e0a458", fill: "#241e14", accent: "#f7d49c", badgeBg: "#2e220d" },
    red: { border: "#df6565", fill: "#261818", accent: "#f9a8a8", badgeBg: "#2f1515" },
    zoneFill: "#141a17",
    zoneStroke: "#29362f",
    busFill: "#17251f",
    busStroke: "#4e7a65",
    busTopLine: "#e0a458",
    sysBusFill: "#17251f",
    text: "#f2efe9",
    textMuted: "#a9b3ab",
    textSubtle: "#7d8c82",
    edge: "#6c7f74",
    edgeMuted: "#4b5c52",
    edgeFocus: "#e0a458",
    pillBg: "#141a17",
    pillText: "#f2efe9",
    cardBorder: "#324239",
    hoverStroke: "#6c7f74",
    selectedStroke: "#e0a458",
    portBg: "#272116",
    portBorder: "#4e7a65",
    portText: "#f7d49c",
    chipBg: "#222e27",
    chipBorder: "#384c41",
    chipText: "#d5ddd7",
    ghostFill: "rgba(169, 179, 171, 0.12)",
    ghostStroke: "#a9b3ab",
    addedBg: "#2e2412",
    addedText: "#f7d49c",
  },
  nordic_slate: {
    green: { border: "#2f8f6b", fill: "#171d2a", accent: "#6ee7b7", badgeBg: "#0d2920" },
    yellow: { border: "#d69e2e", fill: "#211c12", accent: "#fcd34d", badgeBg: "#2b200a" },
    red: { border: "#e05263", fill: "#24141a", accent: "#fda4af", badgeBg: "#2e1017" },
    zoneFill: "#11151e",
    zoneStroke: "#232c3d",
    busFill: "#111c2e",
    busStroke: "#325891",
    busTopLine: "#5ea1ff",
    sysBusFill: "#111c2e",
    text: "#edf2f7",
    textMuted: "#9aa7b8",
    textSubtle: "#738297",
    edge: "#64748b",
    edgeMuted: "#475569",
    edgeFocus: "#5ea1ff",
    pillBg: "#11151e",
    pillText: "#edf2f7",
    cardBorder: "#293448",
    hoverStroke: "#64748b",
    selectedStroke: "#5ea1ff",
    portBg: "#152540",
    portBorder: "#325891",
    portText: "#bfdbfe",
    chipBg: "#1c2436",
    chipBorder: "#33415a",
    chipText: "#cbd5e1",
    ghostFill: "rgba(154, 167, 184, 0.13)",
    ghostStroke: "#9aa7b8",
    addedBg: "#162a4a",
    addedText: "#93c5fd",
  },
  nordic_blueprint: {
    green: { border: "#14b8a6", fill: "#12233c", accent: "#5eead4", badgeBg: "#082b2b" },
    yellow: { border: "#f59e0b", fill: "#1f1d13", accent: "#fcd34d", badgeBg: "#2e1f06" },
    red: { border: "#f43f5e", fill: "#23141f", accent: "#fda4af", badgeBg: "#310d19" },
    zoneFill: "#0b1728",
    zoneStroke: "#1e3758",
    busFill: "#0c243d",
    busStroke: "#0ea5e9",
    busTopLine: "#38bdf8",
    sysBusFill: "#0c243d",
    text: "#f0f7ff",
    textMuted: "#95b2d1",
    textSubtle: "#6d8fb5",
    edge: "#5882b0",
    edgeMuted: "#35567d",
    edgeFocus: "#38bdf8",
    pillBg: "#0b1728",
    pillText: "#f0f7ff",
    cardBorder: "#24436b",
    hoverStroke: "#5882b0",
    selectedStroke: "#38bdf8",
    portBg: "#0e2b4a",
    portBorder: "#0ea5e9",
    portText: "#bae6fd",
    chipBg: "#152b4a",
    chipBorder: "#2a4e7c",
    chipText: "#cfe2f7",
    ghostFill: "rgba(149, 178, 209, 0.14)",
    ghostStroke: "#95b2d1",
    addedBg: "#0c3354",
    addedText: "#7dd3fc",
  },
  default: {
    green: { border: "#1f8a54", fill: "#ffffff", accent: "#145935", badgeBg: "#dcf5e7" },
    yellow: { border: "#c47d0e", fill: "#fffdf6", accent: "#854d0e", badgeBg: "#fef3d6" },
    red: { border: "#c92a3e", fill: "#fff7f8", accent: "#8f1828", badgeBg: "#fde2e6" },
    zoneFill: "#eceae2",
    zoneStroke: "#d2cec2",
    busFill: "#e6edf7",
    busStroke: "#6b8ec9",
    busTopLine: "#8ba9da",
    sysBusFill: "#e6edf7",
    text: "#18202c",
    textMuted: "#546173",
    textSubtle: "#6e7b8c",
    edge: "#647082",
    edgeMuted: "#98a2b0",
    edgeFocus: "#2558b8",
    pillBg: "#faf9f5",
    pillText: "#18202c",
    cardBorder: "#d8d4c8",
    hoverStroke: "#7b8494",
    selectedStroke: "#2558b8",
    portBg: "#e6edf7",
    portBorder: "#6b8ec9",
    portText: "#1c4490",
    chipBg: "#eceae2",
    chipBorder: "#d2cec2",
    chipText: "#334155",
    ghostFill: "rgba(84, 97, 115, 0.12)",
    ghostStroke: "#546173",
    addedBg: "#e6edf7",
    addedText: "#2558b8",
  },
  high_contrast: {
    green: { border: "#00e676", fill: "#000000", accent: "#00e676", badgeBg: "#002912" },
    yellow: { border: "#ffd600", fill: "#000000", accent: "#ffd600", badgeBg: "#2e2400" },
    red: { border: "#ff1744", fill: "#000000", accent: "#ff5252", badgeBg: "#33000a" },
    zoneFill: "#0a0a0a",
    zoneStroke: "#ffffff",
    busFill: "#001429",
    busStroke: "#38bdf8",
    busTopLine: "#7dd3fc",
    sysBusFill: "#001933",
    text: "#ffffff",
    textMuted: "#f8fafc",
    textSubtle: "#e2e8f0",
    edge: "#ffffff",
    edgeMuted: "#cbd5e1",
    edgeFocus: "#38bdf8",
    pillBg: "#000000",
    pillText: "#ffffff",
    cardBorder: "#ffffff",
    hoverStroke: "#ffd600",
    selectedStroke: "#38bdf8",
    portBg: "#001d3d",
    portBorder: "#38bdf8",
    portText: "#ffffff",
    chipBg: "#111827",
    chipBorder: "#ffffff",
    chipText: "#ffffff",
    ghostFill: "rgba(255, 255, 255, 0.12)",
    ghostStroke: "#ffd600",
    addedBg: "#003566",
    addedText: "#7dd3fc",
  },
  colorblind: {
    green: { border: "#0072b2", fill: "#ffffff", accent: "#005a8d", badgeBg: "#dbeafe" },
    yellow: { border: "#d97706", fill: "#fffdf5", accent: "#92400e", badgeBg: "#fef3c7" },
    red: { border: "#be185d", fill: "#fff5fa", accent: "#9d174d", badgeBg: "#fce7f3" },
    zoneFill: "#f8fafc",
    zoneStroke: "#cbd5e1",
    busFill: "#edf3fd",
    busStroke: "#6b93e0",
    busTopLine: "#93b4f4",
    sysBusFill: "#eef4ff",
    text: "#152232",
    textMuted: "#52647a",
    textSubtle: "#64748b",
    edge: "#64748b",
    edgeMuted: "#94a3b8",
    edgeFocus: "#1d5fd6",
    pillBg: "#ffffff",
    pillText: "#1e293b",
    cardBorder: "#cbd5e1",
    hoverStroke: "#475569",
    selectedStroke: "#1d5fd6",
    portBg: "#e8f0fe",
    portBorder: "#9bbaf6",
    portText: "#1346a8",
    chipBg: "#eef2f7",
    chipBorder: "#cbd5e1",
    chipText: "#334155",
    ghostFill: "rgba(100, 116, 139, 0.12)",
    ghostStroke: "#64748b",
    addedBg: "#dbeafe",
    addedText: "#005a8d",
  },
};

export function themeFor(themeName) {
  return CANVAS_THEMES[normalizeTheme(themeName)] || CANVAS_THEMES.dark;
}

export function ghostBadgeForBlock(blockId, ghostDiff) {
  if (!ghostDiff) return null;
  if ((ghostDiff.blocks_added || []).includes(blockId)) return "+";
  if ((ghostDiff.blocks_changed || []).some((b) => b.id === blockId)) return "Δ";
  return null;
}

export function edgeChangeKind(edge, ghostDiff) {
  if (!ghostDiff) return null;
  if ((ghostDiff.edges_added || []).some((e) => e.from === edge.from && e.to === edge.to)) {
    return "+";
  }
  return null;
}

export function drawGhostEdges(ctx, state, inView, tTheme, anchorFn, arrowFn, ghostRectsById = new Map()) {
  const removed = state.ghostDiff?.edges_removed || [];
  for (const e of removed) {
    const fb = state.blocksById.get(e.from) || ghostRectsById.get(e.from);
    const tb = state.blocksById.get(e.to) || ghostRectsById.get(e.to);
    if (!fb || !tb) continue;
    if (!inView(fb.rect) && !inView(tb.rect)) continue;
    const { x1, y1, x2, y2, horizontal } = anchorFn(fb.rect, tb.rect);
    ctx.save();
    ctx.globalAlpha = 0.55;
    ctx.strokeStyle = tTheme.ghostStroke;
    ctx.fillStyle = tTheme.ghostStroke;
    ctx.lineWidth = 1.6;
    ctx.setLineDash([5, 5]);
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    if (horizontal) {
      const midX = (x1 + x2) * 0.5;
      ctx.bezierCurveTo(midX, y1, midX, y2, x2, y2);
      ctx.stroke();
      ctx.setLineDash([]);
      arrowFn(ctx, midX, y2, x2, y2, 6);
    } else {
      const midY = (y1 + y2) * 0.5;
      ctx.bezierCurveTo(x1, midY, x2, midY, x2, y2);
      ctx.stroke();
      ctx.setLineDash([]);
      arrowFn(ctx, x2, midY, x2, y2, 6);
    }
    const mx = (x1 + x2) * 0.5;
    const my = (y1 + y2) * 0.5;
    ctx.fillStyle = tTheme.pillBg;
    ctx.strokeStyle = tTheme.ghostStroke;
    ctx.beginPath();
    ctx.arc(mx, my, 7, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = tTheme.ghostStroke;
    ctx.font = "800 10px Segoe UI, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText("−", mx, my);
    ctx.restore();
  }
}

function overlapsAnyRect(r, zones) {
  for (const z of zones) {
    const zr = z.rect;
    if (r.x < zr.x + zr.w && r.x + r.w > zr.x && r.y < zr.y + zr.h && r.y + r.h > zr.y) {
      return true;
    }
  }
  return false;
}

export function computeGhostBlockLayout(state) {
  const removed = state.ghostDiff?.blocks_removed || [];
  const entries = [];
  const rectsById = new Map();
  if (!removed.length) return { entries, rectsById };

  const zones = state.model?.zones || [];
  let maxZoneRight = 40;
  for (const z of zones) {
    maxZoneRight = Math.max(maxZoneRight, z.rect.x + z.rect.w);
  }
  const perZoneCount = new Map();
  let fallbackIdx = 0;

  for (const gb of removed) {
    const z = state.zonesById.get(gb.zone);
    let rect = null;
    if (z) {
      const idx = perZoneCount.get(gb.zone) || 0;
      perZoneCount.set(gb.zone, idx + 1);
      const cand = { x: z.rect.x + z.rect.w + 18, y: z.rect.y + 44 + idx * 74, w: 192, h: 66 };
      if (!overlapsAnyRect(cand, zones)) rect = cand;
    }
    if (!rect) {
      rect = { x: maxZoneRight + 24, y: 40 + fallbackIdx * 76, w: 192, h: 66 };
      fallbackIdx += 1;
    }
    entries.push({ gb, rect });
    rectsById.set(gb.id, { rect });
  }
  return { entries, rectsById };
}

export function drawGhostBlocks(ctx, state, inView, tTheme, roundedFn, fitFn, ghostEntries) {
  const entries = ghostEntries || computeGhostBlockLayout(state).entries;
  if (!entries.length) return;
  const removedLabel = state.lang === "en" ? "−REMOVED" : "−BORTTAGEN";

  for (const { gb, rect } of entries) {
    if (!inView(rect)) continue;
    ctx.save();
    ctx.globalAlpha = 0.78;
    ctx.fillStyle = tTheme.ghostFill;
    ctx.strokeStyle = tTheme.ghostStroke;
    ctx.lineWidth = 1.5;
    ctx.setLineDash([6, 4]);
    roundedFn(ctx, rect.x, rect.y, rect.w, rect.h, 8);
    ctx.fill();
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.fillStyle = tTheme.text;
    ctx.font = "700 12px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    ctx.fillText(fitFn(ctx, gb.id, 110), rect.x + 10, rect.y + 10);

    ctx.fillStyle = tTheme.ghostStroke;
    ctx.font = "800 9.5px Cascadia Code, Consolas, monospace";
    ctx.textAlign = "right";
    ctx.fillText(removedLabel, rect.x + rect.w - 10, rect.y + 11);

    ctx.fillStyle = tTheme.textMuted;
    ctx.font = "600 10.5px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.fillText(`${gb.zone} · ${gb.file_count} f · ${gb.total_lines} r`, rect.x + 10, rect.y + 36);
    ctx.restore();
  }
}
