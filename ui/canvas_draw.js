import { buildActiveFlowOverlay, drawFlowBlockBadges, drawFlowEdgesOverlay } from "./canvas_flows.js";
import { buildHeatLookup, drawBlockHeatOverlay, drawHeatCouplings } from "./canvas_heat.js";
import {
  computeGhostBlockLayout,
  drawGhostBlocks,
  drawGhostEdges,
  edgeChangeKind,
  ghostBadgeForBlock,
  themeFor,
} from "./canvas_theme.js";
import { findingIcon, statusGlyph } from "./i18n.js";

function palFor(state, health) {
  const palSet = themeFor(state.theme);
  return palSet[health] || palSet.green;
}

export function rectsOverlap(a, b) {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

function drawRoundedRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

function drawArrowHead(ctx, x1, y1, x2, y2, size) {
  const angle = Math.atan2(y2 - y1, x2 - x1);
  ctx.beginPath();
  ctx.moveTo(x2, y2);
  ctx.lineTo(x2 - size * Math.cos(angle - Math.PI / 6), y2 - size * Math.sin(angle - Math.PI / 6));
  ctx.lineTo(x2 - size * Math.cos(angle + Math.PI / 6), y2 - size * Math.sin(angle + Math.PI / 6));
  ctx.closePath();
  ctx.fill();
}

function drawStatusMarker(ctx, cx, cy, health, pal) {
  ctx.save();
  ctx.fillStyle = pal.border;
  if (health === "red") {
    const r = 6.5;
    ctx.beginPath();
    ctx.moveTo(cx, cy - r);
    ctx.lineTo(cx + r, cy);
    ctx.lineTo(cx, cy + r);
    ctx.lineTo(cx - r, cy);
    ctx.closePath();
    ctx.fill();
  } else if (health === "yellow") {
    const r = 6.8;
    ctx.beginPath();
    ctx.moveTo(cx, cy - r);
    ctx.lineTo(cx + r, cy + r * 0.8);
    ctx.lineTo(cx - r, cy + r * 0.8);
    ctx.closePath();
    ctx.fill();
  } else {
    ctx.beginPath();
    ctx.arc(cx, cy, 6, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.fillStyle = "#ffffff";
  ctx.font = "800 8px Segoe UI, sans-serif";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(health === "red" ? "✕" : health === "yellow" ? "!" : "✓", cx, cy + (health === "yellow" ? 1 : 0.4));
  ctx.restore();
}

function fitText(ctx, text, maxW) {
  if (!text) return "";
  if (ctx.measureText(text).width <= maxW) return text;
  let end = text.length;
  while (end > 1 && ctx.measureText(text.slice(0, end) + "…").width > maxW) {
    end -= 1;
  }
  return text.slice(0, end) + "…";
}

function isEdgeVisible(state, edge, focusIds) {
  if (state.hideDetours && edge.redundant && !edge.has_violation) return false;
  if (state.onlyProblems && !edge.has_violation) {
    const fb = state.blocksById.get(edge.from);
    const tb = state.blocksById.get(edge.to);
    if (fb?.health === "green" && tb?.health === "green") return false;
  }
  if (edge.is_bus_edge && !edge.has_violation) {
    return focusIds.has(edge.from) || focusIds.has(edge.to);
  }
  return true;
}

function activeFocusIds(state) {
  const ids = new Set(state.selectedBlockIds);
  if (state.hoveredBlockId) ids.add(state.hoveredBlockId);
  if (state.spotlightPrimary) ids.add(state.spotlightPrimary);
  if (state.selectedEdge) {
    ids.add(state.selectedEdge.from);
    ids.add(state.selectedEdge.to);
  }
  return ids;
}

export function drawSystemView(ctx, state, inView) {
  state.visibleBlockEdgeCount = 0;
  state.renderedEdges = [];
  const isEn = state.lang === "en";
  const tTheme = themeFor(state.theme);
  const redPal = palFor(state, "red");

  for (const ze of state.model.zone_edges) {
    const fz = state.zonesById.get(ze.from_zone);
    const tz = state.zonesById.get(ze.to_zone);
    if (!fz || !tz) continue;
    if (state.onlyProblems && !ze.has_violation) continue;
    const x1 = fz.rect.x + fz.rect.w * 0.5;
    const y1 = fz.rect.y + fz.rect.h;
    const x2 = tz.rect.x + tz.rect.w * 0.5;
    const y2 = tz.rect.y;
    const ctrlY = (y1 + y2) * 0.5;

    ctx.save();
    ctx.strokeStyle = ze.has_violation ? redPal.border : tTheme.edge;
    ctx.fillStyle = ctx.strokeStyle;
    ctx.lineWidth = ze.has_violation ? 2.6 : 1.8;
    if (ze.has_violation) ctx.setLineDash([8, 3]);
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.bezierCurveTo(x1, ctrlY, x2, ctrlY, x2, y2 - 4);
    ctx.stroke();
    ctx.setLineDash([]);
    drawArrowHead(ctx, x2, ctrlY, x2, y2, 8);

    const lx = (x1 + x2) * 0.5;
    const pillW = ze.has_violation ? 42 : 32;
    ctx.fillStyle = ze.has_violation ? redPal.badgeBg : tTheme.pillBg;
    ctx.strokeStyle = ze.has_violation ? redPal.border : tTheme.edgeMuted;
    ctx.lineWidth = 1;
    drawRoundedRect(ctx, lx - pillW / 2, ctrlY - 10, pillW, 20, 10);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = ze.has_violation ? redPal.accent : tTheme.pillText;
    ctx.font = "700 11px Segoe UI, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(ze.has_violation ? `✕ ${ze.block_edge_count}` : String(ze.block_edge_count), lx, ctrlY);
    ctx.restore();
  }

  for (const z of state.model.zones) {
    if (!inView(z.rect)) continue;
    const pal = palFor(state, z.health);
    const dim = state.onlyProblems && z.health === "green";
    const keepGreenStroke = state.theme === "high_contrast" || state.theme === "colorblind";
    const isCalmGreen = z.health === "green" && !keepGreenStroke;
    ctx.save();
    ctx.globalAlpha = dim ? 0.16 : 1;
    ctx.fillStyle = z.is_bus ? tTheme.sysBusFill : pal.fill;
    ctx.strokeStyle = isCalmGreen ? (z.is_bus ? tTheme.busStroke : tTheme.cardBorder) : pal.border;
    ctx.lineWidth = z.health === "red" ? 2.0 : z.health === "yellow" ? 1.8 : 1.3;
    drawRoundedRect(ctx, z.rect.x, z.rect.y, z.rect.w, z.rect.h, 12);
    ctx.fill();
    ctx.stroke();
    drawStatusMarker(ctx, z.rect.x + z.rect.w - 18, z.rect.y + 22, z.health, pal);

    ctx.fillStyle = tTheme.text;
    ctx.font = "700 17px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    ctx.fillText(fitText(ctx, z.name, z.rect.w - 50), z.rect.x + 18, z.rect.y + 18);

    ctx.fillStyle = tTheme.textMuted;
    ctx.font = "600 13px Segoe UI, sans-serif";
    const busWord = isEn ? "Foundation" : "Grundplatta";
    const hasBus = z.name.toLowerCase().includes("grundplatta") || z.name.toLowerCase().includes("foundation");
    const busLabel = z.is_bus && !hasBus ? ` · ${busWord}` : "";
    const bWord = isEn ? (z.block_count === 1 ? "block" : "blocks") : (z.block_count === 1 ? "kloss" : "klossar");
    const fWord = isEn ? (z.file_count === 1 ? "file" : "files") : (z.file_count === 1 ? "fil" : "filer");
    const layerWord = isEn ? "Layer" : "Lager";
    const subText = `${layerWord} ${z.layer}${busLabel} · ${z.block_count} ${bWord} · ${z.file_count} ${fWord}`;
    ctx.fillText(fitText(ctx, subText, z.rect.w - 36), z.rect.x + 18, z.rect.y + 46);

    if (z.red_count > 0 || z.yellow_count > 0) {
      const glyph = z.red_count > 0 ? "✕" : "▲";
      const badge = z.red_count > 0
        ? `${glyph} ${z.red_count} ${isEn ? "err" : "fel"}`
        : `${glyph} ${z.yellow_count} ${isEn ? "warn" : "varning"}`;
      ctx.fillStyle = pal.badgeBg;
      drawRoundedRect(ctx, z.rect.x + 18, z.rect.y + 74, 118, 24, 999);
      ctx.fill();
      ctx.fillStyle = pal.accent;
      ctx.font = "700 12px Segoe UI, sans-serif";
      ctx.fillText(badge, z.rect.x + 28, z.rect.y + 80);
    }
    ctx.restore();
  }
}

function edgeAnchorPoints(fb, tb) {
  const fCy = fb.y + fb.h * 0.5;
  const tCy = tb.y + tb.h * 0.5;
  if (Math.abs(fCy - tCy) < Math.max(fb.h, tb.h) * 0.9) {
    if (fb.x + fb.w <= tb.x) return { x1: fb.x + fb.w, y1: fCy, x2: tb.x, y2: tCy, horizontal: true };
    if (tb.x + tb.w <= fb.x) return { x1: fb.x, y1: fCy, x2: tb.x + tb.w, y2: tCy, horizontal: true };
  }
  if (fb.y + fb.h <= tb.y) {
    return { x1: fb.x + fb.w * 0.5, y1: fb.y + fb.h, x2: tb.x + tb.w * 0.5, y2: tb.y, horizontal: false };
  }
  return { x1: fb.x + fb.w * 0.5, y1: fb.y, x2: tb.x + tb.w * 0.5, y2: tb.y + tb.h, horizontal: false };
}

function edgeCurveGeometry(fb, tb) {
  const { x1, y1, x2, y2, horizontal } = edgeAnchorPoints(fb, tb);
  const cx1 = horizontal ? (x1 + x2) * 0.5 : x1;
  const cy1 = horizontal ? y1 : (y1 + y2) * 0.5;
  const cx2 = horizontal ? (x1 + x2) * 0.5 : x2;
  const cy2 = horizontal ? y2 : (y1 + y2) * 0.5;
  const mx = 0.125 * x1 + 0.375 * cx1 + 0.375 * cx2 + 0.125 * x2;
  const my = 0.125 * y1 + 0.375 * cy1 + 0.375 * cy2 + 0.125 * y2;
  return { x1, y1, cx1, cy1, cx2, cy2, x2, y2, mx, my, horizontal };
}

function sameEdge(a, b) {
  return Boolean(a && b && a.from === b.from && a.to === b.to);
}

function uniqueFindingIcons(findings) {
  const seen = [];
  for (const f of findings || []) {
    const icon = findingIcon(f.rule);
    if (!seen.includes(icon)) seen.push(icon);
  }
  return seen.slice(0, 3).join("");
}

export function drawCityView(ctx, state, inView) {
  const focusIds = activeFocusIds(state);
  const spotlightSet = state.spotlightSet;
  const isEn = state.lang === "en";
  const tTheme = themeFor(state.theme);
  const redPal = palFor(state, "red");
  const yellowPal = palFor(state, "yellow");
  const heatMap = state.heatReport ? buildHeatLookup(state.heatReport) : null;
  const heatPair = state.selectedHeatPair;
  const flowOverlay = state.activeFlowId ? buildActiveFlowOverlay(state.model, state.activeFlowId) : null;

  for (const z of state.model.zones) {
    if (!inView(z.rect)) continue;
    const zoneHasFlow = flowOverlay
      ? (state.blocksByZone.get(z.id) || []).some((b) => flowOverlay.blockIds.has(b.id))
      : true;
    const zoneDim =
      (state.onlyProblems && z.health === "green") ||
      (state.selectedZoneId && state.selectedZoneId !== z.id) ||
      (flowOverlay && !zoneHasFlow);
    ctx.save();
    ctx.globalAlpha = zoneDim ? 0.25 : 1;
    ctx.fillStyle = z.is_bus ? tTheme.busFill : tTheme.zoneFill;
    ctx.strokeStyle = z.is_bus ? tTheme.busStroke : tTheme.zoneStroke;
    ctx.lineWidth = z.is_bus ? 1.8 : 1.3;
    drawRoundedRect(ctx, z.rect.x, z.rect.y, z.rect.w, z.rect.h, 11);
    ctx.fill();
    ctx.stroke();

    if (z.is_bus) {
      ctx.strokeStyle = tTheme.busTopLine;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(z.rect.x + 10, z.rect.y + 4);
      ctx.lineTo(z.rect.x + z.rect.w - 10, z.rect.y + 4);
      ctx.stroke();
    }

    ctx.fillStyle = tTheme.textSubtle;
    ctx.font = "700 12px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillText("⋮⋮", z.rect.x + 12, z.rect.y + 22);

    ctx.fillStyle = tTheme.text;
    ctx.font = "700 13px Segoe UI, sans-serif";
    const busWord = isEn ? "Foundation" : "Grundplatta";
    const hasBus = z.name.toLowerCase().includes("grundplatta") || z.name.toLowerCase().includes("foundation");
    const label = z.is_bus && !hasBus ? `${z.name} · ${busWord}` : z.name;
    ctx.fillText(fitText(ctx, label, z.rect.w - 115), z.rect.x + 30, z.rect.y + 22);

    ctx.fillStyle = tTheme.textSubtle;
    ctx.font = "600 11px Segoe UI, sans-serif";
    ctx.textAlign = "right";
    ctx.fillText(`L${z.layer} · ${z.block_count} ${isEn ? "b" : "k"}`, z.rect.x + z.rect.w - 12, z.rect.y + 22);
    ctx.restore();
  }

  let drawnEdges = 0;
  state.renderedEdges = [];
  const hasSelectedEdge = Boolean(state.selectedEdge);
  for (const edge of state.model.block_edges) {
    if (!isEdgeVisible(state, edge, focusIds)) continue;
    const fb = state.blocksById.get(edge.from);
    const tb = state.blocksById.get(edge.to);
    if (!fb || !tb) continue;
    if (!inView(fb.rect) && !inView(tb.rect)) continue;
    drawnEdges += 1;

    const isSelectedEdge = sameEdge(state.selectedEdge, edge);
    const isHoveredEdge = sameEdge(state.hoveredEdge, edge);
    const highlighted = isSelectedEdge || isHoveredEdge || focusIds.has(edge.from) || focusIds.has(edge.to);
    const edgeDiff = edgeChangeKind(edge, state.ghostDiff);
    const dimmed =
      (hasSelectedEdge && !isSelectedEdge && !spotlightSet) ||
      (spotlightSet && !highlighted && !edge.has_violation) ||
      (state.onlyProblems && !edge.has_violation);
    const geom = edgeCurveGeometry(fb.rect, tb.rect);
    state.renderedEdges.push({
      from: edge.from,
      to: edge.to,
      has_violation: edge.has_violation,
      redundant: edge.redundant,
      file_edge_count: edge.file_edge_count,
      geom,
    });

    ctx.save();
    ctx.globalAlpha = flowOverlay
      ? 0.09
      : isSelectedEdge ? 1.0 : isHoveredEdge ? 0.96 : dimmed ? 0.12 : highlighted || edgeDiff ? 0.95 : 0.65;
    ctx.strokeStyle = edge.has_violation
      ? redPal.border
      : isSelectedEdge || isHoveredEdge || edgeDiff || highlighted
        ? tTheme.edgeFocus
        : edge.redundant ? tTheme.edgeMuted : tTheme.edge;
    ctx.fillStyle = ctx.strokeStyle;
    const baseW = edge.has_violation ? 2.4 : highlighted || edgeDiff ? 2.0 : 1.3;
    ctx.lineWidth = isSelectedEdge ? 3.2 : isHoveredEdge ? baseW + 1.1 : baseW;
    if (edge.has_violation) ctx.setLineDash([8, 3]);
    else if (edge.redundant) ctx.setLineDash([4, 4]);

    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();
    ctx.setLineDash([]);
    drawArrowHead(ctx, geom.cx2, geom.cy2, geom.x2, geom.y2, isSelectedEdge ? 9 : 7);

    if ((edge.has_violation || edgeDiff) && (!dimmed || isSelectedEdge)) {
      const dualBadge = edge.has_violation && edgeDiff;
      ctx.fillStyle = edge.has_violation ? redPal.badgeBg : tTheme.addedBg;
      ctx.strokeStyle = edge.has_violation ? redPal.border : tTheme.edgeFocus;
      ctx.lineWidth = isSelectedEdge ? 1.8 : 1.2;
      ctx.beginPath();
      ctx.arc(geom.mx, geom.my, dualBadge ? 9.5 : isSelectedEdge ? 8.5 : 7, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = edge.has_violation ? redPal.accent : tTheme.addedText;
      ctx.font = "800 8px Segoe UI, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(dualBadge ? "+✕" : edge.has_violation ? "✕" : "+", geom.mx, geom.my + 0.3);
    } else if (isSelectedEdge) {
      const label = `${edge.file_edge_count} f`;
      const pillW = Math.max(30, label.length * 7 + 12);
      ctx.fillStyle = tTheme.pillBg;
      ctx.strokeStyle = tTheme.edgeFocus;
      ctx.lineWidth = 1.6;
      drawRoundedRect(ctx, geom.mx - pillW * 0.5, geom.my - 9.5, pillW, 19, 9.5);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = tTheme.pillText;
      ctx.font = "700 10px Segoe UI, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(label, geom.mx, geom.my + 0.3);
    }
    ctx.restore();
  }
  state.visibleBlockEdgeCount = drawnEdges;
  const ghostLayout = state.ghostDiff ? computeGhostBlockLayout(state) : null;
  if (ghostLayout) {
    drawGhostEdges(ctx, state, inView, tTheme, edgeAnchorPoints, drawArrowHead, ghostLayout.rectsById);
  }

  for (const b of state.model.blocks) {
    if (!inView(b.rect)) continue;
    const pal = palFor(state, b.health);
    const isSelected = state.selectedBlockIds.includes(b.id);
    const isHovered = state.hoveredBlockId === b.id;
    const dimByProblems = state.onlyProblems && b.health === "green";
    const dimBySpotlight = spotlightSet && !spotlightSet.has(b.id);
    const dimBySelectedEdge =
      hasSelectedEdge && !spotlightSet && b.id !== state.selectedEdge.from && b.id !== state.selectedEdge.to;
    const dimByHeatPair =
      Boolean(heatPair) && b.id !== heatPair.block_a && b.id !== heatPair.block_b;
    const dimByZone = state.selectedZoneId && b.zone !== state.selectedZoneId;
    const dimByFlow = flowOverlay && !flowOverlay.blockIds.has(b.id);
    const heatEntry = heatMap ? heatMap.get(b.id) : null;
    const ghostTag = ghostBadgeForBlock(b.id, state.ghostDiff);

    const keepGreenStroke = state.theme === "high_contrast" || state.theme === "colorblind";
    const isCalmGreen = b.health === "green" && !keepGreenStroke;
    const baseStroke = isCalmGreen ? tTheme.cardBorder : pal.border;
    const baseLineWidth = b.health === "red" ? 2.0 : b.health === "yellow" ? 1.8 : 1.3;

    ctx.save();
    ctx.globalAlpha = dimByProblems || dimBySpotlight || dimBySelectedEdge || dimByHeatPair || dimByZone || dimByFlow ? 0.24 : 1;
    ctx.fillStyle = pal.fill;
    ctx.strokeStyle = isSelected ? tTheme.selectedStroke : isHovered ? tTheme.hoverStroke : baseStroke;
    ctx.lineWidth = isSelected ? 2.4 : baseLineWidth;
    if (b.status === "planned") ctx.setLineDash([5, 3]);
    drawRoundedRect(ctx, b.rect.x, b.rect.y, b.rect.w, b.rect.h, 8);
    ctx.fill();
    ctx.stroke();
    ctx.setLineDash([]);
    const heatBadgeW = heatEntry ? drawBlockHeatOverlay(ctx, b, heatEntry, state, drawRoundedRect) : 0;

    ctx.fillStyle = isCalmGreen ? tTheme.cardBorder : pal.border;
    drawRoundedRect(ctx, b.rect.x, b.rect.y, 5, b.rect.h, [8, 0, 0, 8]);
    ctx.fill();

    ctx.fillStyle = tTheme.text;
    ctx.font = "700 13px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    ctx.fillText(fitText(ctx, b.id, b.rect.w - (ghostTag ? 82 : 64)), b.rect.x + 12, b.rect.y + 10);

    if (ghostTag) {
      ctx.fillStyle = tTheme.addedBg;
      drawRoundedRect(ctx, b.rect.x + b.rect.w - 64, b.rect.y + 9, 18, 16, 4);
      ctx.fill();
      ctx.fillStyle = tTheme.addedText;
      ctx.font = "800 10px Cascadia Code, Consolas, monospace";
      ctx.textAlign = "center";
      ctx.fillText(ghostTag, b.rect.x + b.rect.w - 55, b.rect.y + 11);
    }

    if (b.port_code) {
      ctx.fillStyle = b.health === "green" ? tTheme.portBg : pal.badgeBg;
      ctx.strokeStyle = b.health === "green" ? tTheme.portBorder : pal.border;
      ctx.lineWidth = 1;
      drawRoundedRect(ctx, b.rect.x + b.rect.w - 42, b.rect.y + 8, 34, 18, 5);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = b.health === "green" ? tTheme.portText : pal.accent;
      ctx.font = "700 9.5px Cascadia Code, Consolas, monospace";
      ctx.textAlign = "center";
      const label = b.health === "green" ? b.port_code : `${statusGlyph(b.health, b.status)} ${b.port_code}`;
      ctx.fillText(label, b.rect.x + b.rect.w - 25, b.rect.y + 11.5);
    } else {
      drawStatusMarker(ctx, b.rect.x + b.rect.w - 15, b.rect.y + 17, b.health, pal);
    }

    const overLines = b.max_file_lines > state.model.max_file_lines;
    const warnLines = !overLines && b.max_file_lines * 10 >= state.model.max_file_lines * 9;
    ctx.textAlign = "left";
    ctx.fillStyle = overLines ? redPal.accent : warnLines ? yellowPal.accent : tTheme.textMuted;
    ctx.font = "600 11px Segoe UI, sans-serif";
    const lineIcon = overLines || warnLines ? " ↕" : "";
    const facadeIcon = b.facade ? " · 🔒" : "";
    const infoText = `${b.file_count} f · ${b.max_file_lines}/${state.model.max_file_lines}${lineIcon}${facadeIcon}`;
    const infoMaxW = heatBadgeW > 0 ? Math.max(40, b.rect.w - heatBadgeW - 30) : b.rect.w - 24;
    ctx.fillText(fitText(ctx, infoText, infoMaxW), b.rect.x + 12, b.rect.y + 33);

    let px = b.rect.x + 12;
    const py = b.rect.y + 56;
    const shownPorts = (b.bus_ports || []).slice(0, 3);
    for (const code of shownPorts) {
      ctx.fillStyle = tTheme.chipBg;
      ctx.strokeStyle = tTheme.chipBorder;
      ctx.lineWidth = 1;
      drawRoundedRect(ctx, px, py, 26, 17, 4);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = tTheme.chipText;
      ctx.font = "700 10px Cascadia Code, Consolas, monospace";
      ctx.textAlign = "center";
      ctx.fillText(code, px + 13, py + 3);
      px += 30;
    }
    if ((b.bus_ports || []).length > 3) {
      ctx.fillStyle = tTheme.textSubtle;
      ctx.font = "600 10px Segoe UI, sans-serif";
      ctx.textAlign = "left";
      ctx.fillText(`+${b.bus_ports.length - 3}`, px + 2, py + 3);
    }
    if (b.findings.length > 0) {
      const icons = uniqueFindingIcons(b.findings);
      ctx.fillStyle = pal.accent;
      ctx.font = "700 11px Segoe UI, sans-serif";
      ctx.textAlign = "right";
      ctx.fillText(`${icons} ${b.findings.length}`, b.rect.x + b.rect.w - 10, py + 2);
    }
    ctx.restore();
  }
  if (ghostLayout) {
    drawGhostBlocks(ctx, state, inView, tTheme, drawRoundedRect, fitText, ghostLayout.entries);
  }
  if (heatMap) {
    drawHeatCouplings(ctx, state, inView, edgeCurveGeometry, drawRoundedRect, rectsOverlap);
  } else {
    state.renderedHeatCouplings = [];
  }
  if (flowOverlay) {
    drawFlowEdgesOverlay(ctx, state, flowOverlay, edgeCurveGeometry, drawArrowHead, drawRoundedRect);
    drawFlowBlockBadges(ctx, state, flowOverlay, drawRoundedRect);
  }
}
