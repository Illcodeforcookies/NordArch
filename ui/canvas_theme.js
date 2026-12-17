export const CANVAS_THEMES = {
  default: {
    green: { border: "#16a34a", fill: "#ffffff", accent: "#15803d", badgeBg: "#dcfce7" },
    yellow: { border: "#d97706", fill: "#fffdf5", accent: "#b45309", badgeBg: "#fef3c7" },
    red: { border: "#dc2626", fill: "#fff6f6", accent: "#b91c1c", badgeBg: "#fee2e2" },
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
    addedText: "#1d4ed8",
  },
  dark: {
    green: { border: "#22c55e", fill: "#131c2e", accent: "#4ade80", badgeBg: "#052e16" },
    yellow: { border: "#f59e0b", fill: "#1f1a10", accent: "#fbbf24", badgeBg: "#451a03" },
    red: { border: "#f43f5e", fill: "#23121a", accent: "#fb7185", badgeBg: "#4c0519" },
    zoneFill: "#162032",
    zoneStroke: "#334155",
    busFill: "#14223d",
    busStroke: "#3b82f6",
    busTopLine: "#60a5fa",
    sysBusFill: "#172554",
    text: "#f1f5f9",
    textMuted: "#cbd5e1",
    textSubtle: "#94a3b8",
    edge: "#94a3b8",
    edgeMuted: "#64748b",
    edgeFocus: "#60a5fa",
    pillBg: "#0f172a",
    pillText: "#e2e8f0",
    cardBorder: "#334155",
    hoverStroke: "#94a3b8",
    selectedStroke: "#60a5fa",
    portBg: "#1e3a8a",
    portBorder: "#3b82f6",
    portText: "#dbeafe",
    chipBg: "#1e293b",
    chipBorder: "#475569",
    chipText: "#cbd5e1",
    ghostFill: "rgba(148, 163, 184, 0.14)",
    ghostStroke: "#94a3b8",
    addedBg: "#1e3a8a",
    addedText: "#93c5fd",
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
  return CANVAS_THEMES[themeName] || CANVAS_THEMES.default;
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
