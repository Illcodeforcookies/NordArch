const HEAT_THEMES = {
  dark: {
    fill1: "rgba(56, 189, 248, 0.14)",
    fill2: "rgba(245, 158, 11, 0.20)",
    fill3: "rgba(249, 115, 22, 0.28)",
    bar1: "#38bdf8",
    bar2: "#f59e0b",
    bar3: "#f97316",
    pillBg: "#2c1c10",
    pillBorder: "#f97316",
    pillText: "#fed7aa",
    couplingStroke: "#fb923c",
    couplingBadgeBg: "#2b1910",
    couplingBadgeText: "#fdba74",
  },
  nordic_pine: {
    fill1: "rgba(96, 165, 250, 0.14)",
    fill2: "rgba(224, 164, 88, 0.21)",
    fill3: "rgba(229, 107, 79, 0.28)",
    bar1: "#60a5fa",
    bar2: "#e0a458",
    bar3: "#e56b4f",
    pillBg: "#2a1d17",
    pillBorder: "#e56b4f",
    pillText: "#fdd4c8",
    couplingStroke: "#e88b5a",
    couplingBadgeBg: "#291c15",
    couplingBadgeText: "#f7c7a7",
  },
  nordic_slate: {
    fill1: "rgba(94, 161, 255, 0.14)",
    fill2: "rgba(245, 158, 11, 0.20)",
    fill3: "rgba(249, 115, 22, 0.28)",
    bar1: "#5ea1ff",
    bar2: "#f59e0b",
    bar3: "#f97316",
    pillBg: "#261b12",
    pillBorder: "#f97316",
    pillText: "#fed7aa",
    couplingStroke: "#fb923c",
    couplingBadgeBg: "#241911",
    couplingBadgeText: "#fdba74",
  },
  nordic_blueprint: {
    fill1: "rgba(56, 189, 248, 0.16)",
    fill2: "rgba(250, 204, 21, 0.21)",
    fill3: "rgba(249, 115, 22, 0.30)",
    bar1: "#38bdf8",
    bar2: "#facc15",
    bar3: "#f97316",
    pillBg: "#2a1c12",
    pillBorder: "#fb923c",
    pillText: "#ffedd5",
    couplingStroke: "#fdba74",
    couplingBadgeBg: "#231a15",
    couplingBadgeText: "#ffedd5",
  },
  default: {
    fill1: "rgba(14, 116, 144, 0.11)",
    fill2: "rgba(217, 119, 6, 0.16)",
    fill3: "rgba(234, 88, 12, 0.23)",
    bar1: "#0284c7",
    bar2: "#d97706",
    bar3: "#ea580c",
    pillBg: "#fff7ed",
    pillBorder: "#c2410c",
    pillText: "#9a3412",
    couplingStroke: "#c2410c",
    couplingBadgeBg: "#fff7ed",
    couplingBadgeText: "#9a3412",
  },
  high_contrast: {
    fill1: "rgba(0, 114, 178, 0.18)",
    fill2: "rgba(230, 159, 0, 0.24)",
    fill3: "rgba(213, 94, 0, 0.32)",
    bar1: "#0072b2",
    bar2: "#e69f00",
    bar3: "#d55e00",
    pillBg: "#111111",
    pillBorder: "#ffffff",
    pillText: "#ffd166",
    couplingStroke: "#ffb703",
    couplingBadgeBg: "#111111",
    couplingBadgeText: "#ffd166",
  },
  colorblind: {
    fill1: "rgba(0, 114, 178, 0.15)",
    fill2: "rgba(230, 159, 0, 0.21)",
    fill3: "rgba(213, 94, 0, 0.29)",
    bar1: "#0072b2",
    bar2: "#e69f00",
    bar3: "#d55e00",
    pillBg: "#2c1d0e",
    pillBorder: "#e69f00",
    pillText: "#fde68a",
    couplingStroke: "#e69f00",
    couplingBadgeBg: "#2c1d0e",
    couplingBadgeText: "#fde68a",
  },
};

const MAX_DRAWN_COUPLINGS = 8;

function heatPaletteFor(theme) {
  return HEAT_THEMES[theme] || HEAT_THEMES.dark;
}

export function buildHeatLookup(heatReport) {
  const map = new Map();
  for (const item of heatReport?.blocks || []) {
    map.set(item.block_id, item);
  }
  return map;
}

function sameHeatPair(a, b) {
  if (!a || !b) return false;
  return (
    (a.block_a === b.block_a && a.block_b === b.block_b) ||
    (a.block_a === b.block_b && a.block_b === b.block_a)
  );
}

function cubicPoint(geom, u) {
  const m = 1 - u;
  return {
    x: m * m * m * geom.x1 + 3 * m * m * u * geom.cx1 + 3 * m * u * u * geom.cx2 + u * u * u * geom.x2,
    y: m * m * m * geom.y1 + 3 * m * m * u * geom.cy1 + 3 * m * u * u * geom.cy2 + u * u * u * geom.y2,
  };
}

function pointInRectPad(pt, r, pad) {
  return pt.x >= r.x - pad && pt.x <= r.x + r.w + pad && pt.y >= r.y - pad && pt.y <= r.y + r.h + pad;
}

function scoreCouplingRoute(geom, pillW, ba, bb, allBlocks, allZones, placedBadges, rectsOverlap) {
  const badgeRect = { x: geom.mx - pillW * 0.5 - 2, y: geom.my - 10.5, w: pillW + 4, h: 21 };
  let score = 0;
  for (const blk of allBlocks) {
    if (rectsOverlap(badgeRect, blk.rect)) score += 10000;
  }
  for (const u of [0.15, 0.25, 0.35, 0.5, 0.65, 0.75, 0.85]) {
    const pt = cubicPoint(geom, u);
    for (const other of allBlocks) {
      if (other.id === ba.id || other.id === bb.id) continue;
      if (pointInRectPad(pt, other.rect, 3)) score += 1000;
    }
  }
  for (const z of allZones) {
    const headRect = { x: z.rect.x, y: z.rect.y, w: z.rect.w, h: 38 };
    if (rectsOverlap(badgeRect, headRect)) score += 8000;
  }
  for (const prev of placedBadges) {
    if (rectsOverlap(badgeRect, prev)) score += 8000;
  }
  return { score, badgeRect };
}

function buildSameRowGeom(ba, bb, dir, drop) {
  const x1 = ba.rect.x + ba.rect.w * 0.5;
  const x2 = bb.rect.x + bb.rect.w * 0.5;
  const y1 = dir > 0 ? ba.rect.y + ba.rect.h : ba.rect.y;
  const y2 = dir > 0 ? bb.rect.y + bb.rect.h : bb.rect.y;
  const cx1 = x1;
  const cy1 = y1 + dir * drop;
  const cx2 = x2;
  const cy2 = y2 + dir * drop;
  return {
    x1,
    y1,
    cx1,
    cy1,
    cx2,
    cy2,
    x2,
    y2,
    mx: (x1 + x2) * 0.5,
    my: 0.125 * y1 + 0.375 * cy1 + 0.375 * cy2 + 0.125 * y2,
  };
}

function chooseSameRowCoupling(ba, bb, pillW, allBlocks, allZones, placedBadges, rectsOverlap) {
  const candidates = [];
  for (const dir of [1, -1]) {
    for (const drop of [32, 44, 58, 76, 92]) candidates.push({ dir, drop });
  }
  if (ba.zone === bb.zone) {
    const z = allZones.find((item) => item.id === ba.zone);
    if (z) {
      const botY = Math.max(ba.rect.y + ba.rect.h, bb.rect.y + bb.rect.h);
      const topY = Math.min(ba.rect.y, bb.rect.y);
      const downClear = Math.round((z.rect.y + z.rect.h - botY + 24) / 0.75);
      const upClear = Math.round((topY - z.rect.y + 24) / 0.75);
      if (downClear > 20) {
        candidates.push({ dir: 1, drop: downClear });
        candidates.push({ dir: 1, drop: downClear + 24 });
      }
      if (upClear > 20) {
        candidates.push({ dir: -1, drop: upClear });
        candidates.push({ dir: -1, drop: upClear + 24 });
      }
    }
  }
  let best = null;
  for (const cand of candidates) {
    const geom = buildSameRowGeom(ba, bb, cand.dir, cand.drop);
    const { score, badgeRect } = scoreCouplingRoute(geom, pillW, ba, bb, allBlocks, allZones, placedBadges, rectsOverlap);
    const total = score + cand.drop * 0.4 + (cand.dir < 0 ? 4 : 0);
    if (!best || total < best.total) best = { geom, badgeRect, total };
  }
  return best;
}

function buildSideArcGeom(ba, bb, side, bulge) {
  const x1 = side > 0 ? ba.rect.x + ba.rect.w : ba.rect.x;
  const x2 = side > 0 ? bb.rect.x + bb.rect.w : bb.rect.x;
  const y1 = ba.rect.y + ba.rect.h * 0.5;
  const y2 = bb.rect.y + bb.rect.h * 0.5;
  const cx1 = x1 + side * bulge;
  const cy1 = y1;
  const cx2 = x2 + side * bulge;
  const cy2 = y2;
  return {
    x1,
    y1,
    cx1,
    cy1,
    cx2,
    cy2,
    x2,
    y2,
    mx: 0.125 * x1 + 0.375 * cx1 + 0.375 * cx2 + 0.125 * x2,
    my: 0.125 * y1 + 0.375 * cy1 + 0.375 * cy2 + 0.125 * y2,
  };
}

function chooseCrossRowCoupling(base, ba, bb, pillW, allBlocks, allZones, placedBadges, rectsOverlap) {
  const dx = base.x2 - base.x1;
  const dy = base.y2 - base.y1;
  const len = Math.max(1, Math.hypot(dx, dy));
  const bow = Math.min(46, Math.max(22, len * 0.14));
  const candidates = [];
  for (const mult of [1, -1, 1.55, -1.55, 2.4, -2.4]) {
    const nx = (-dy / len) * bow * mult;
    const ny = (dx / len) * bow * mult;
    const cx1 = base.cx1 + nx;
    const cy1 = base.cy1 + ny;
    const cx2 = base.cx2 + nx;
    const cy2 = base.cy2 + ny;
    const curveBase = { x1: base.x1, y1: base.y1, cx1, cy1, cx2, cy2, x2: base.x2, y2: base.y2 };
    for (const u of [0.5, 0.36, 0.64, 0.25, 0.75]) {
      const pt = cubicPoint(curveBase, u);
      candidates.push({
        geom: { ...curveBase, mx: pt.x, my: pt.y },
        bias: Math.abs(mult) * 6 + Math.abs(u - 0.5) * 40,
      });
    }
  }
  const sameCol = Math.abs((ba.rect.x + ba.rect.w * 0.5) - (bb.rect.x + bb.rect.w * 0.5)) < Math.max(ba.rect.w, bb.rect.w) * 0.8;
  const vGap = Math.max(bb.rect.y - (ba.rect.y + ba.rect.h), ba.rect.y - (bb.rect.y + bb.rect.h));
  if (sameCol || vGap < 44) {
    const minBulge = Math.max(48, Math.ceil(pillW * 0.85));
    for (const side of [-1, 1]) {
      for (const bulge of [minBulge, minBulge + 30]) {
        candidates.push({
          geom: buildSideArcGeom(ba, bb, side, bulge),
          bias: bulge * 0.12 + 2,
        });
      }
    }
  }
  let best = null;
  for (const cand of candidates) {
    const { score, badgeRect } = scoreCouplingRoute(cand.geom, pillW, ba, bb, allBlocks, allZones, placedBadges, rectsOverlap);
    const total = score + cand.bias;
    if (!best || total < best.total) best = { geom: cand.geom, badgeRect, total };
  }
  return best;
}

export function drawHeatCouplings(ctx, state, inView, edgeCurveGeometry, drawRoundedRect, rectsOverlap) {
  state.renderedHeatCouplings = [];
  const couplings = state.heatReport?.hidden_couplings || [];
  if (!couplings.length) return;
  const hPal = heatPaletteFor(state.theme);
  const selected = state.selectedHeatPair;
  const allBlocks = state.model?.blocks || [];
  const allZones = state.model?.zones || [];
  const placedBadges = [];

  const shown = couplings.filter((c, idx) => idx < MAX_DRAWN_COUPLINGS || sameHeatPair(selected, c));
  const drawnItems = [];
  for (const c of shown) {
    const ba = state.blocksById.get(c.block_a);
    const bb = state.blocksById.get(c.block_b);
    if (!ba || !bb) continue;
    if (!inView(ba.rect) && !inView(bb.rect)) continue;

    const isSelected = sameHeatPair(selected, c);
    const isHovered = sameHeatPair(state.hoveredHeatPair, c);
    const dimmed = Boolean(selected && !isSelected);
    const label = `⇄ ${c.shared_commits}c`;
    ctx.save();
    ctx.font = "700 10px Cascadia Code, Consolas, monospace";
    const pillW = Math.max(42, Math.ceil(ctx.measureText(label).width) + 14);
    ctx.restore();

    const base = edgeCurveGeometry(ba.rect, bb.rect);
    const sameRow = Math.abs((ba.rect.y + ba.rect.h * 0.5) - (bb.rect.y + bb.rect.h * 0.5)) < Math.max(ba.rect.h, bb.rect.h) * 0.9;
    const picked = sameRow
      ? chooseSameRowCoupling(ba, bb, pillW, allBlocks, allZones, placedBadges, rectsOverlap)
      : chooseCrossRowCoupling(base, ba, bb, pillW, allBlocks, allZones, placedBadges, rectsOverlap);
    const { geom, badgeRect } = picked;
    placedBadges.push(badgeRect);

    state.renderedHeatCouplings.push({
      block_a: c.block_a,
      block_b: c.block_b,
      shared_commits: c.shared_commits,
      pillW,
      sameRow,
      geom,
    });
    drawnItems.push({ geom, pillW, label, isSelected, isHovered, dimmed });
  }

  // Pass 1: alla streckade bågar underst så ingen linje korsar texten i en kopplingsbricka.
  for (const item of drawnItems) {
    const { geom, isSelected, isHovered, dimmed } = item;
    ctx.save();
    ctx.globalAlpha = isSelected ? 1 : isHovered ? 0.96 : dimmed ? 0.16 : 0.88;
    ctx.strokeStyle = hPal.couplingStroke;
    ctx.lineWidth = isSelected ? 3.2 : isHovered ? 2.8 : 2.1;
    ctx.setLineDash([4, 5]);
    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.restore();
  }

  // Pass 2: alla brickor överst (valda/hovrade sist).
  drawnItems.sort((a, b) => Number(a.isSelected || a.isHovered) - Number(b.isSelected || b.isHovered));
  for (const item of drawnItems) {
    const { geom, pillW, label, isSelected, isHovered, dimmed } = item;
    ctx.save();
    ctx.globalAlpha = isSelected ? 1 : isHovered ? 0.96 : dimmed ? 0.16 : 0.88;
    ctx.fillStyle = hPal.couplingBadgeBg;
    ctx.strokeStyle = hPal.couplingStroke;
    ctx.lineWidth = isSelected ? 1.8 : 1.2;
    drawRoundedRect(ctx, geom.mx - pillW * 0.5, geom.my - 9.5, pillW, 19, 9.5);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = hPal.couplingBadgeText;
    ctx.font = "700 10px Cascadia Code, Consolas, monospace";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, geom.mx, geom.my + 0.4);
    ctx.restore();
  }
}

export function drawBlockHeatOverlay(ctx, b, heatEntry, state, drawRoundedRect) {
  if (!heatEntry || !heatEntry.commits) return 0;
  const hPal = heatPaletteFor(state.theme);
  const lvl = Math.min(3, Math.max(1, heatEntry.heat_level || 1));
  const fill = lvl === 3 ? hPal.fill3 : lvl === 2 ? hPal.fill2 : hPal.fill1;
  const barColor = lvl === 3 ? hPal.bar3 : lvl === 2 ? hPal.bar2 : hPal.bar1;

  ctx.fillStyle = fill;
  drawRoundedRect(ctx, b.rect.x + 5, b.rect.y + 1, Math.max(0, b.rect.w - 6), Math.max(0, b.rect.h - 2), [0, 7, 7, 0]);
  ctx.fill();

  const barTrackX = b.rect.x + 12;
  const barTrackW = Math.max(12, b.rect.w - 24);
  const barY = b.rect.y + b.rect.h - 8;
  const fillW = Math.max(4, Math.round((barTrackW * Math.min(100, Math.max(6, heatEntry.heat_pct))) / 100));
  ctx.fillStyle = "rgba(128, 128, 128, 0.22)";
  drawRoundedRect(ctx, barTrackX, barY, barTrackW, 3.5, 2);
  ctx.fill();
  ctx.fillStyle = barColor;
  drawRoundedRect(ctx, barTrackX, barY, fillW, 3.5, 2);
  ctx.fill();

  const badge = `${heatEntry.commits}c`;
  ctx.font = "700 9.5px Cascadia Code, Consolas, monospace";
  const badgeW = Math.min(Math.floor(b.rect.w * 0.45), Math.max(30, Math.ceil(ctx.measureText(badge).width) + 12));
  const badgeX = b.rect.x + b.rect.w - badgeW - 10;
  const badgeY = b.rect.y + 31;
  ctx.fillStyle = hPal.pillBg;
  ctx.strokeStyle = hPal.pillBorder;
  ctx.lineWidth = 1;
  drawRoundedRect(ctx, badgeX, badgeY, badgeW, 16, 4);
  ctx.fill();
  ctx.stroke();
  ctx.fillStyle = hPal.pillText;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(badge, badgeX + badgeW * 0.5, badgeY + 8.3);
  return badgeW;
}
