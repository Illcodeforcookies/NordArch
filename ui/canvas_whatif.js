import { t } from "./i18n.js";

function signedNum(n) {
  const v = Number(n || 0);
  return v >= 0 ? `+${v}` : String(v);
}

export function buildActiveWhatifOverlay(whatifState) {
  const r = whatifState?.result;
  if (!r) return null;
  const op = r.op || (whatifState.op === "add_edge"
    ? { op: "add_edge", from: whatifState.from, to: whatifState.to }
    : whatifState.op === "move_block"
      ? { op: "move_block", block: whatifState.block, to_zone: whatifState.to_zone }
      : null);
  const affectedIds = new Set(r.affected_blocks || []);
  if (op?.op === "add_edge") {
    if (op.from) affectedIds.add(op.from);
    if (op.to) affectedIds.add(op.to);
  } else if (op?.op === "move_block" && op.block) {
    affectedIds.add(op.block);
  }
  return {
    ok: Boolean(r.ok),
    deltaRed: Number(r.delta_red || 0),
    deltaYellow: Number(r.delta_yellow || 0),
    newCyclesCount: (r.new_cycles || []).length,
    op,
    affectedIds,
    isImprovement: Boolean(r.ok && Number(r.delta_red || 0) < 0),
  };
}

export function drawWhatifOverlay(ctx, state, overlay, routeEdge, placePill, drawArrowHead, drawRoundedRect, themeSet) {
  if (!overlay) return;
  const tone = !overlay.ok
    ? themeSet.red
    : overlay.isImprovement
      ? themeSet.green
      : themeSet.yellow;
  const strokeColor = tone.border;
  const haloColor = !overlay.ok
    ? "rgba(229, 83, 107, 0.28)"
    : overlay.isImprovement
      ? "rgba(46, 160, 98, 0.26)"
      : "rgba(167, 139, 250, 0.26)";
  const pillBg = tone.badgeBg;
  const pillText = tone.accent;
  const lang = state.lang || "en";
  const allBlocks = state.model?.blocks || [];
  const allZones = state.model?.zones || [];
  const obstacles = allBlocks.map((b) => ({
    x: b.rect.x - 4,
    y: b.rect.y - 4,
    w: b.rect.w + 8,
    h: b.rect.h + 8,
  }));

  // Highlight affected blocks with outer halo and crisp border.
  for (const bid of overlay.affectedIds) {
    const blk = state.blocksById.get(bid);
    if (!blk) continue;
    const isEndpoint =
      (overlay.op?.op === "add_edge" && (bid === overlay.op.from || bid === overlay.op.to)) ||
      (overlay.op?.op === "move_block" && bid === overlay.op.block);
    ctx.save();
    ctx.strokeStyle = haloColor;
    ctx.lineWidth = isEndpoint ? 8 : 5;
    drawRoundedRect(ctx, blk.rect.x - 2, blk.rect.y - 2, blk.rect.w + 4, blk.rect.h + 4, 10);
    ctx.stroke();

    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = isEndpoint ? 2.8 : 2.0;
    if (!isEndpoint) ctx.setLineDash([6, 4]);
    drawRoundedRect(ctx, blk.rect.x - 1, blk.rect.y - 1, blk.rect.w + 2, blk.rect.h + 2, 9);
    ctx.stroke();
    ctx.restore();
  }

  // Draw the simulated operation arrow and pill.
  if (overlay.op?.op === "add_edge") {
    const fb = state.blocksById.get(overlay.op.from);
    const tb = state.blocksById.get(overlay.op.to);
    if (!fb || !tb || overlay.op.from === overlay.op.to) return;
    const geom = routeEdge(fb.rect, tb.rect, allBlocks, allZones, overlay.op.from, overlay.op.to, 0);

    ctx.save();
    ctx.strokeStyle = haloColor;
    ctx.lineWidth = 10;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();

    ctx.strokeStyle = strokeColor;
    ctx.fillStyle = strokeColor;
    ctx.lineWidth = 3.2;
    ctx.setLineDash([8, 5]);
    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();
    ctx.setLineDash([]);
    drawArrowHead(ctx, geom.cx2, geom.cy2, geom.x2, geom.y2, 11);

    const key = overlay.ok ? "whatif.map_pill_edge_ok" : "whatif.map_pill_edge_fail";
    const label = t(lang, key, {
      from: overlay.op.from,
      to: overlay.op.to,
      delta_red: signedNum(overlay.deltaRed),
    });
    ctx.font = "700 10px Cascadia Code, Consolas, monospace";
    const pillW = Math.max(72, Math.ceil(ctx.measureText(label).width) + 16);
    const pillH = 21;
    const pillRect = placePill(geom, pillW, pillH, obstacles);
    ctx.fillStyle = pillBg;
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = 1.6;
    drawRoundedRect(ctx, pillRect.x, pillRect.y, pillRect.w, pillRect.h, 10.5);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = pillText;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, pillRect.x + pillRect.w * 0.5, pillRect.y + pillRect.h * 0.5 + 0.5);
    ctx.restore();
  } else if (overlay.op?.op === "move_block") {
    const blk = state.blocksById.get(overlay.op.block);
    const tz = state.zonesById.get(overlay.op.to_zone);
    if (!blk || !tz) return;
    ctx.save();
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = 2.6;
    ctx.setLineDash([8, 5]);
    drawRoundedRect(ctx, tz.rect.x - 2, tz.rect.y - 2, tz.rect.w + 4, tz.rect.h + 4, 13);
    ctx.stroke();
    ctx.setLineDash([]);

    const geom = routeEdge(blk.rect, tz.rect, allBlocks, allZones, overlay.op.block, "", 0);
    ctx.strokeStyle = haloColor;
    ctx.lineWidth = 9;
    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();

    ctx.strokeStyle = strokeColor;
    ctx.fillStyle = strokeColor;
    ctx.lineWidth = 3.0;
    ctx.setLineDash([8, 5]);
    ctx.beginPath();
    ctx.moveTo(geom.x1, geom.y1);
    ctx.bezierCurveTo(geom.cx1, geom.cy1, geom.cx2, geom.cy2, geom.x2, geom.y2);
    ctx.stroke();
    ctx.setLineDash([]);
    drawArrowHead(ctx, geom.cx2, geom.cy2, geom.x2, geom.y2, 11);

    const key = overlay.ok ? "whatif.map_pill_move_ok" : "whatif.map_pill_move_fail";
    const label = t(lang, key, {
      zone: overlay.op.to_zone,
      delta_red: signedNum(overlay.deltaRed),
    });
    ctx.font = "700 10px Cascadia Code, Consolas, monospace";
    const pillW = Math.max(72, Math.ceil(ctx.measureText(label).width) + 16);
    const pillH = 21;
    const pillRect = placePill(geom, pillW, pillH, obstacles);
    ctx.fillStyle = pillBg;
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = 1.6;
    drawRoundedRect(ctx, pillRect.x, pillRect.y, pillRect.w, pillRect.h, 10.5);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = pillText;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, pillRect.x + pillRect.w * 0.5, pillRect.y + pillRect.h * 0.5 + 0.5);
    ctx.restore();
  }
}
