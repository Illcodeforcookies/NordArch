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

export function drawHeatCouplings(ctx, state, inView, edgeCurveGeometry, drawRoundedRect) {
  state.renderedHeatCouplings = [];
  const couplings = state.heatReport?.hidden_couplings || [];
  if (!couplings.length) return;
  const hPal = heatPaletteFor(state.theme);
  const selected = state.selectedHeatPair;

  const shown = couplings.filter((c, idx) => idx < MAX_DRAWN_COUPLINGS || sameHeatPair(selected, c));
  for (const c of shown) {
    const ba = state.blocksById.get(c.block_a);
    const bb = state.blocksById.get(c.block_b);
    if (!ba || !bb) continue;
    if (!inView(ba.rect) && !inView(bb.rect)) continue;

    const isSelected = sameHeatPair(selected, c);
    const isHovered = sameHeatPair(state.hoveredHeatPair, c);
    const dimmed = Boolean(selected && !isSelected);
    const base = edgeCurveGeometry(ba.rect, bb.rect);
    const sameRow = Math.abs((ba.rect.y + ba.rect.h * 0.5) - (bb.rect.y + bb.rect.h * 0.5)) < Math.max(ba.rect.h, bb.rect.h) * 0.9;
    let geom;
    if (sameRow) {
      // Böj horisontella dolda kopplingsbågar ovanför/under klossarna så brickan aldrig hamnar i ett smalt gap mellan två grannkort.
      const x1 = ba.rect.x + ba.rect.w * 0.5;
      const y1 = ba.rect.y + ba.rect.h;
      const x2 = bb.rect.x + bb.rect.w * 0.5;
      const y2 = bb.rect.y + bb.rect.h;
      const span = Math.abs(x2 - x1);
      const drop = Math.min(72, Math.max(46, span * 0.22));
      const cx1 = x1;
      const cy1 = y1 + drop;
      const cx2 = x2;
      const cy2 = y2 + drop;
      const mx = (x1 + x2) * 0.5;
      const my = 0.125 * y1 + 0.375 * cy1 + 0.375 * cy2 + 0.125 * y2;
      geom = { x1, y1, cx1, cy1, cx2, cy2, x2, y2, mx, my };
    } else {
      const dx = base.x2 - base.x1;
      const dy = base.y2 - base.y1;
      const len = Math.max(1, Math.hypot(dx, dy));
      const bow = Math.min(46, Math.max(22, len * 0.14));
      const nx = (-dy / len) * bow;
      const ny = (dx / len) * bow;
      const cx1 = base.cx1 + nx;
      const cy1 = base.cy1 + ny;
      const cx2 = base.cx2 + nx;
      const cy2 = base.cy2 + ny;
      const mx = 0.125 * base.x1 + 0.375 * cx1 + 0.375 * cx2 + 0.125 * base.x2;
      const my = 0.125 * base.y1 + 0.375 * cy1 + 0.375 * cy2 + 0.125 * base.y2;
      geom = { x1: base.x1, y1: base.y1, cx1, cy1, cx2, cy2, x2: base.x2, y2: base.y2, mx, my };
    }
    const { mx, my } = geom;

    state.renderedHeatCouplings.push({
      block_a: c.block_a,
      block_b: c.block_b,
      shared_commits: c.shared_commits,
      geom,
    });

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

    const label = `⇄ ${c.shared_commits}c`;
    const pillW = Math.max(38, label.length * 6.5 + 12);
    ctx.fillStyle = hPal.couplingBadgeBg;
    ctx.strokeStyle = hPal.couplingStroke;
    ctx.lineWidth = isSelected ? 1.8 : 1.2;
    drawRoundedRect(ctx, mx - pillW * 0.5, my - 9.5, pillW, 19, 9.5);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = hPal.couplingBadgeText;
    ctx.font = "700 10px Cascadia Code, Consolas, monospace";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, mx, my + 0.4);
    ctx.restore();
  }
}

export function drawBlockHeatOverlay(ctx, b, heatEntry, state, drawRoundedRect) {
  if (!heatEntry || !heatEntry.commits) return;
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
  const badgeW = Math.max(30, badge.length * 6.5 + 10);
  const badgeX = b.rect.x + b.rect.w - badgeW - 10;
  const badgeY = b.rect.y + 31;
  ctx.fillStyle = hPal.pillBg;
  ctx.strokeStyle = hPal.pillBorder;
  ctx.lineWidth = 1;
  drawRoundedRect(ctx, badgeX, badgeY, badgeW, 16, 4);
  ctx.fill();
  ctx.stroke();
  ctx.fillStyle = hPal.pillText;
  ctx.font = "700 9.5px Cascadia Code, Consolas, monospace";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(badge, badgeX + badgeW * 0.5, badgeY + 8.3);
}
