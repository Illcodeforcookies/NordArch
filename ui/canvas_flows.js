import { normalizeTheme } from "./i18n.js";

const FLOW_THEMES = {
  dark: {
    stroke: "#a78bfa",
    strokeOver: "#f43f5e",
    badgeBg: "#6d28d9",
    badgeText: "#ffffff",
    badgeOverBg: "#be123c",
    pillBg: "#1e1b2e",
    pillBorder: "#a78bfa",
    pillText: "#ede9fe",
    pillOverBg: "#31101d",
    pillOverBorder: "#fb7185",
    pillOverText: "#ffe4e6",
    halo: "rgba(167, 139, 250, 0.22)",
    haloOver: "rgba(244, 63, 94, 0.26)",
  },
  nordic_pine: {
    stroke: "#e0a458",
    strokeOver: "#ef6c6c",
    badgeBg: "#9a6324",
    badgeText: "#fffaf0",
    badgeOverBg: "#b91c1c",
    pillBg: "#241e14",
    pillBorder: "#e0a458",
    pillText: "#fef3c7",
    pillOverBg: "#2f1515",
    pillOverBorder: "#f87171",
    pillOverText: "#fee2e2",
    halo: "rgba(224, 164, 88, 0.22)",
    haloOver: "rgba(239, 108, 108, 0.24)",
  },
  nordic_slate: {
    stroke: "#5ea1ff",
    strokeOver: "#f43f5e",
    badgeBg: "#1d4ed8",
    badgeText: "#f8fafc",
    badgeOverBg: "#be123c",
    pillBg: "#111c2e",
    pillBorder: "#5ea1ff",
    pillText: "#dbeafe",
    pillOverBg: "#2e1017",
    pillOverBorder: "#fb7185",
    pillOverText: "#ffe4e6",
    halo: "rgba(94, 161, 255, 0.22)",
    haloOver: "rgba(244, 63, 94, 0.24)",
  },
  nordic_blueprint: {
    stroke: "#38bdf8",
    strokeOver: "#fb7185",
    badgeBg: "#0369a1",
    badgeText: "#f0f9ff",
    badgeOverBg: "#be123c",
    pillBg: "#0c243d",
    pillBorder: "#38bdf8",
    pillText: "#e0f2fe",
    pillOverBg: "#310d19",
    pillOverBorder: "#fb7185",
    pillOverText: "#ffe4e6",
    halo: "rgba(56, 189, 248, 0.22)",
    haloOver: "rgba(251, 113, 133, 0.24)",
  },
  default: {
    stroke: "#2558b8",
    strokeOver: "#c92a3e",
    badgeBg: "#1d4ed8",
    badgeText: "#ffffff",
    badgeOverBg: "#b91c1c",
    pillBg: "#eff6ff",
    pillBorder: "#2558b8",
    pillText: "#1e3a8a",
    pillOverBg: "#fff1f2",
    pillOverBorder: "#c92a3e",
    pillOverText: "#881337",
    halo: "rgba(37, 88, 184, 0.16)",
    haloOver: "rgba(201, 42, 62, 0.18)",
  },
  high_contrast: {
    stroke: "#38bdf8",
    strokeOver: "#ff5252",
    badgeBg: "#38bdf8",
    badgeText: "#000000",
    badgeOverBg: "#ff5252",
    pillBg: "#000000",
    pillBorder: "#38bdf8",
    pillText: "#ffffff",
    pillOverBg: "#240008",
    pillOverBorder: "#ff5252",
    pillOverText: "#ffffff",
    halo: "rgba(56, 189, 248, 0.30)",
    haloOver: "rgba(255, 82, 82, 0.30)",
  },
  colorblind: {
    stroke: "#0072b2",
    strokeOver: "#d55e00",
    badgeBg: "#0072b2",
    badgeText: "#ffffff",
    badgeOverBg: "#d55e00",
    pillBg: "#e0f2fe",
    pillBorder: "#0072b2",
    pillText: "#003f66",
    pillOverBg: "#fff7ed",
    pillOverBorder: "#d55e00",
    pillOverText: "#7c2d12",
    halo: "rgba(0, 114, 178, 0.20)",
    haloOver: "rgba(213, 94, 0, 0.22)",
  },
};

function flowTheme(theme) {
  return FLOW_THEMES[normalizeTheme(theme)] || FLOW_THEMES.dark;
}

function formatMs(val) {
  const num = Number(val);
  if (!Number.isFinite(num)) return "";
  return num >= 100 || Number.isInteger(num) ? `${Math.round(num)}` : num.toFixed(1);
}

export function buildActiveFlowOverlay(model, flowId) {
  if (!model || !flowId) return null;
  const flow = (model.flows || []).find((f) => f.id === flowId);
  if (!flow || !Array.isArray(flow.steps) || flow.steps.length === 0) return null;

  const stepByBlock = new Map();
  const blockIds = new Set();
  const stepEdges = [];
  let plannedTotalMs = 0;
  let actualStepSum = 0;
  let hasStepActual = false;

  flow.steps.forEach((st, idx) => {
    const order = idx + 1;
    const budgetMs = Number(st.budget_ms || 0);
    const actualMs = Number.isFinite(Number(st.actual_ms)) ? Number(st.actual_ms) : null;
    plannedTotalMs += budgetMs;
    if (actualMs !== null) {
      hasStepActual = true;
      actualStepSum += actualMs;
    }
    const overStep = actualMs !== null && budgetMs > 0 && actualMs > budgetMs;
    blockIds.add(st.block);

    const existing = stepByBlock.get(st.block) || {
      orders: [],
      plannedMs: 0,
      actualMs: null,
      over: false,
      action: st.action || "",
    };
    existing.orders.push(order);
    existing.plannedMs += budgetMs;
    if (actualMs !== null) {
      existing.actualMs = (existing.actualMs ?? 0) + actualMs;
    }
    existing.over = existing.over || overStep;
    stepByBlock.set(st.block, existing);

    if (idx > 0) {
      const prev = flow.steps[idx - 1];
      stepEdges.push({
        order: idx,
        from: prev.block,
        to: st.block,
        over: overStep,
        budgetMs,
        actualMs,
      });
    }
  });

  const flowActualTotal = Number.isFinite(Number(flow.actual_total_ms))
    ? Number(flow.actual_total_ms)
    : hasStepActual
      ? actualStepSum
      : null;
  const budgetMs = Number(flow.budget_ms || 0);
  const actualOverBudget =
    typeof flow.actual_over_budget === "boolean"
      ? flow.actual_over_budget
      : flowActualTotal !== null && budgetMs > 0
        ? flowActualTotal > budgetMs
        : plannedTotalMs > budgetMs;

  return {
    flow,
    blockIds,
    stepByBlock,
    stepEdges,
    stepCount: flow.steps.length,
    budgetMs,
    plannedTotalMs,
    actualTotalMs: flowActualTotal,
    actualOverBudget,
  };
}

function measureBlockBadgeRects(ctx, state, overlay) {
  const rects = [];
  for (const [blockId, info] of overlay.stepByBlock.entries()) {
    const blk = state.blocksById.get(blockId);
    if (!blk) continue;
    const stepText = info.orders.join("·");
    ctx.font = "800 10.5px Segoe UI, sans-serif";
    const bw = Math.max(20, Math.ceil(ctx.measureText(stepText).width) + 10);
    const bx = blk.rect.x - 6;
    const by = blk.rect.y - 11;
    rects.push({ x: bx, y: by, w: bw, h: 19 });
    const msText = info.actualMs !== null
      ? `${info.over ? "▲ " : ""}${formatMs(info.actualMs)}/${formatMs(info.plannedMs)} ms`
      : info.plannedMs > 0
        ? `${formatMs(info.plannedMs)} ms`
        : "";
    if (msText) {
      ctx.font = "700 9px Cascadia Code, Consolas, monospace";
      const mw = Math.ceil(ctx.measureText(msText).width) + 9;
      rects.push({ x: bx + bw + 4, y: by + 1.5, w: mw, h: 16 });
    }
  }
  return rects;
}

export function drawFlowEdgesOverlay(ctx, state, overlay, routeEdge, placePill, drawArrowHead, drawRoundedRect) {
  if (!overlay) return;
  const pal = flowTheme(state.theme);
  const isColorblind = state.theme === "colorblind" || state.theme === "high_contrast";
  const allBlocks = state.model?.blocks || [];
  const allZones = state.model?.zones || [];

  const placedObstacles = [
    ...allBlocks.map((b) => ({ x: b.rect.x - 3, y: b.rect.y - 3, w: b.rect.w + 6, h: b.rect.h + 6 })),
    ...measureBlockBadgeRects(ctx, state, overlay),
  ];
  state.renderedFlowPills = [];
  state.renderedFlowEdges = [];

  for (let i = 0; i < overlay.stepEdges.length; i += 1) {
    const se = overlay.stepEdges[i];
    const fb = state.blocksById.get(se.from);
    const tb = state.blocksById.get(se.to);
    if (!fb || !tb || se.from === se.to) continue;

    const geom = routeEdge(fb.rect, tb.rect, allBlocks, allZones, se.from, se.to, i);
    state.renderedFlowEdges.push({ from: se.from, to: se.to, geom });
    const mainColor = se.over ? pal.strokeOver : pal.stroke;

    ctx.save();
    ctx.strokeStyle = se.over ? pal.haloOver : pal.halo;
    ctx.lineWidth = 8.5;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();

    ctx.strokeStyle = mainColor;
    ctx.fillStyle = mainColor;
    ctx.lineWidth = 3.1;
    if (se.over && isColorblind) ctx.setLineDash([8, 4]);
    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();
    ctx.setLineDash([]);
    drawArrowHead(ctx, geom.cx2, geom.cy2, geom.x2, geom.y2, 10.5);

    // Concise hop label on edge (durations live on each block badge to avoid duplication).
    const label = se.over ? `${se.order}→${se.order + 1} ▲` : `${se.order}→${se.order + 1}`;
    ctx.font = "700 9.5px Cascadia Code, Consolas, monospace";
    const pillW = Math.max(38, Math.ceil(ctx.measureText(label).width) + 12);
    const pillH = 17;
    const pillRect = placePill(geom, pillW, pillH, placedObstacles);
    placedObstacles.push(pillRect);
    state.renderedFlowPills.push({ label, rect: pillRect });

    ctx.fillStyle = se.over ? pal.pillOverBg : pal.pillBg;
    ctx.strokeStyle = se.over ? pal.pillOverBorder : pal.pillBorder;
    ctx.lineWidth = 1.4;
    drawRoundedRect(ctx, pillRect.x, pillRect.y, pillRect.w, pillRect.h, 8.5);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = se.over ? pal.pillOverText : pal.pillText;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, pillRect.x + pillRect.w * 0.5, pillRect.y + pillRect.h * 0.5 + 0.4);
    ctx.restore();
  }
}

export function drawFlowBlockBadges(ctx, state, overlay, drawRoundedRect) {
  if (!overlay) return;
  const pal = flowTheme(state.theme);

  for (const [blockId, info] of overlay.stepByBlock.entries()) {
    const blk = state.blocksById.get(blockId);
    if (!blk) continue;
    const isOver = info.over;
    const stepText = info.orders.join("·");
    const badgeColor = isOver ? pal.badgeOverBg : pal.badgeBg;

    ctx.save();
    ctx.strokeStyle = isOver ? pal.strokeOver : pal.stroke;
    ctx.lineWidth = 2.6;
    drawRoundedRect(ctx, blk.rect.x - 1, blk.rect.y - 1, blk.rect.w + 2, blk.rect.h + 2, 9);
    ctx.stroke();

    ctx.font = "800 10.5px Segoe UI, sans-serif";
    const bw = Math.max(20, Math.ceil(ctx.measureText(stepText).width) + 10);
    const bh = 19;
    const bx = blk.rect.x - 6;
    const by = blk.rect.y - 11;
    ctx.fillStyle = badgeColor;
    ctx.strokeStyle = state.theme === "default" || state.theme === "colorblind" ? "#ffffff" : "#0b0e14";
    ctx.lineWidth = 1.8;
    drawRoundedRect(ctx, bx, by, bw, bh, 9.5);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = pal.badgeText;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(stepText, bx + bw * 0.5, by + bh * 0.5 + 0.4);

    const msText = info.actualMs !== null
      ? `${isOver ? "▲ " : ""}${formatMs(info.actualMs)}/${formatMs(info.plannedMs)} ms`
      : info.plannedMs > 0
        ? `${formatMs(info.plannedMs)} ms`
        : "";
    if (msText) {
      ctx.font = "700 9px Cascadia Code, Consolas, monospace";
      const mw = Math.ceil(ctx.measureText(msText).width) + 9;
      const mx = bx + bw + 4;
      const my = by + 1.5;
      ctx.fillStyle = isOver ? pal.pillOverBg : pal.pillBg;
      ctx.strokeStyle = isOver ? pal.pillOverBorder : pal.pillBorder;
      ctx.lineWidth = 1.2;
      drawRoundedRect(ctx, mx, my, mw, 16, 8);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = isOver ? pal.pillOverText : pal.pillText;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(msText, mx + mw * 0.5, my + 8.4);
    }
    ctx.restore();
  }
}
