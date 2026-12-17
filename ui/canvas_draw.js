export const STATUS_COLORS = {
  green: { border: "#16a34a", fill: "#ffffff", accent: "#15803d", badgeBg: "#dcfce7" },
  yellow: { border: "#d97706", fill: "#fffdf5", accent: "#b45309", badgeBg: "#fef3c7" },
  red: { border: "#dc2626", fill: "#fff6f6", accent: "#b91c1c", badgeBg: "#fee2e2" },
};

export function rectsOverlap(a, b) {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

function drawRoundedRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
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

function drawArrowHead(ctx, x1, y1, x2, y2, size) {
  const angle = Math.atan2(y2 - y1, x2 - x1);
  ctx.beginPath();
  ctx.moveTo(x2, y2);
  ctx.lineTo(x2 - size * Math.cos(angle - Math.PI / 6), y2 - size * Math.sin(angle - Math.PI / 6));
  ctx.lineTo(x2 - size * Math.cos(angle + Math.PI / 6), y2 - size * Math.sin(angle + Math.PI / 6));
  ctx.closePath();
  ctx.fill();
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
  return ids;
}

export function drawSystemView(ctx, state, inView) {
  state.visibleBlockEdgeCount = 0;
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
    ctx.strokeStyle = ze.has_violation ? "#dc2626" : "#64748b";
    ctx.fillStyle = ctx.strokeStyle;
    ctx.lineWidth = ze.has_violation ? 2.6 : 1.8;
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.bezierCurveTo(x1, ctrlY, x2, ctrlY, x2, y2 - 4);
    ctx.stroke();
    drawArrowHead(ctx, x2, ctrlY, x2, y2, 8);

    const lx = (x1 + x2) * 0.5;
    const ly = ctrlY;
    ctx.fillStyle = ze.has_violation ? "#fee2e2" : "#ffffff";
    ctx.strokeStyle = ze.has_violation ? "#dc2626" : "#94a3b8";
    ctx.lineWidth = 1;
    drawRoundedRect(ctx, lx - 16, ly - 10, 32, 20, 10);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = ze.has_violation ? "#991b1b" : "#1e293b";
    ctx.font = "700 11px Segoe UI, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(String(ze.block_edge_count), lx, ly);
    ctx.restore();
  }

  for (const z of state.model.zones) {
    if (!inView(z.rect)) continue;
    const pal = STATUS_COLORS[z.health] || STATUS_COLORS.green;
    const dim = state.onlyProblems && z.health === "green";
    ctx.save();
    ctx.globalAlpha = dim ? 0.16 : 1;
    ctx.fillStyle = z.is_bus ? "#eef4ff" : pal.fill;
    ctx.strokeStyle = pal.border;
    ctx.lineWidth = 2;
    drawRoundedRect(ctx, z.rect.x, z.rect.y, z.rect.w, z.rect.h, 12);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = "#152232";
    ctx.font = "700 17px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    ctx.fillText(fitText(ctx, z.name, z.rect.w - 36), z.rect.x + 18, z.rect.y + 18);

    ctx.fillStyle = "#52647a";
    ctx.font = "600 13px Segoe UI, sans-serif";
    const hasBusWord = z.name.toLowerCase().includes("grundplatta");
    const busLabel = z.is_bus && !hasBusWord ? " · Grundplatta" : "";
    const bWord = z.block_count === 1 ? "kloss" : "klossar";
    const fWord = z.file_count === 1 ? "fil" : "filer";
    const subText = `Lager ${z.layer}${busLabel} · ${z.block_count} ${bWord} · ${z.file_count} ${fWord}`;
    ctx.fillText(fitText(ctx, subText, z.rect.w - 36), z.rect.x + 18, z.rect.y + 46);

    if (z.red_count > 0 || z.yellow_count > 0) {
      const badge = z.red_count > 0 ? `● ${z.red_count} fel` : `● ${z.yellow_count} varning`;
      ctx.fillStyle = pal.badgeBg;
      drawRoundedRect(ctx, z.rect.x + 18, z.rect.y + 74, 108, 24, 999);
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
  // Om klossarna ligger i ungefär samma höjdband, rita horisontell sida-till-sida-pil så pilspetsen aldrig göms.
  if (Math.abs(fCy - tCy) < Math.max(fb.h, tb.h) * 0.9) {
    if (fb.x + fb.w <= tb.x) {
      return { x1: fb.x + fb.w, y1: fCy, x2: tb.x, y2: tCy, horizontal: true };
    }
    if (tb.x + tb.w <= fb.x) {
      return { x1: fb.x, y1: fCy, x2: tb.x + tb.w, y2: tCy, horizontal: true };
    }
  }
  if (fb.y + fb.h <= tb.y) {
    return { x1: fb.x + fb.w * 0.5, y1: fb.y + fb.h, x2: tb.x + tb.w * 0.5, y2: tb.y, horizontal: false };
  }
  return { x1: fb.x + fb.w * 0.5, y1: fb.y, x2: tb.x + tb.w * 0.5, y2: tb.y + tb.h, horizontal: false };
}

export function drawCityView(ctx, state, inView) {
  const focusIds = activeFocusIds(state);
  const spotlightSet = state.spotlightSet;

  for (const z of state.model.zones) {
    if (!inView(z.rect)) continue;
    const zoneDim =
      (state.onlyProblems && z.health === "green") ||
      (state.selectedZoneId && state.selectedZoneId !== z.id);
    ctx.save();
    ctx.globalAlpha = zoneDim ? 0.25 : 1;
    ctx.fillStyle = z.is_bus ? "#edf3fd" : "#f8fafc";
    ctx.strokeStyle = z.is_bus ? "#6b93e0" : "#cbd5e1";
    ctx.lineWidth = z.is_bus ? 1.8 : 1.3;
    drawRoundedRect(ctx, z.rect.x, z.rect.y, z.rect.w, z.rect.h, 11);
    ctx.fill();
    ctx.stroke();

    if (z.is_bus) {
      ctx.strokeStyle = "#93b4f4";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(z.rect.x + 10, z.rect.y + 4);
      ctx.lineTo(z.rect.x + z.rect.w - 10, z.rect.y + 4);
      ctx.stroke();
    }

    ctx.fillStyle = "#64748b";
    ctx.font = "700 12px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillText("⋮⋮", z.rect.x + 12, z.rect.y + 22);

    ctx.fillStyle = "#152232";
    ctx.font = "700 13px Segoe UI, sans-serif";
    const hasBusWord = z.name.toLowerCase().includes("grundplatta");
    const label = z.is_bus && !hasBusWord ? `${z.name} · Grundplatta` : z.name;
    ctx.fillText(fitText(ctx, label, z.rect.w - 115), z.rect.x + 30, z.rect.y + 22);

    ctx.fillStyle = "#64748b";
    ctx.font = "600 11px Segoe UI, sans-serif";
    ctx.textAlign = "right";
    ctx.fillText(`L${z.layer} · ${z.block_count} k`, z.rect.x + z.rect.w - 12, z.rect.y + 22);
    ctx.restore();
  }

  let drawnEdges = 0;
  for (const edge of state.model.block_edges) {
    if (!isEdgeVisible(state, edge, focusIds)) continue;
    const fb = state.blocksById.get(edge.from);
    const tb = state.blocksById.get(edge.to);
    if (!fb || !tb) continue;
    if (!inView(fb.rect) && !inView(tb.rect)) continue;
    drawnEdges += 1;

    const highlighted = focusIds.has(edge.from) || focusIds.has(edge.to);
    const dimmed = (spotlightSet && !highlighted && !edge.has_violation) || (state.onlyProblems && !edge.has_violation);
    const { x1, y1, x2, y2, horizontal } = edgeAnchorPoints(fb.rect, tb.rect);

    ctx.save();
    ctx.globalAlpha = dimmed ? 0.1 : highlighted ? 0.95 : 0.65;
    ctx.strokeStyle = edge.has_violation
      ? "#dc2626"
      : highlighted
        ? "#1d5fd6"
        : edge.redundant
          ? "#94a3b8"
          : "#64748b";
    ctx.fillStyle = ctx.strokeStyle;
    ctx.lineWidth = edge.has_violation ? 2.4 : highlighted ? 2.0 : 1.3;
    if (edge.redundant && !edge.has_violation) {
      ctx.setLineDash([4, 4]);
    }
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    if (horizontal) {
      const midX = (x1 + x2) * 0.5;
      ctx.bezierCurveTo(midX, y1, midX, y2, x2, y2);
      ctx.stroke();
      ctx.setLineDash([]);
      drawArrowHead(ctx, midX, y2, x2, y2, 7);
    } else {
      const midY = (y1 + y2) * 0.5;
      ctx.bezierCurveTo(x1, midY, x2, midY, x2, y2);
      ctx.stroke();
      ctx.setLineDash([]);
      drawArrowHead(ctx, x2, midY, x2, y2, 7);
    }
    ctx.restore();
  }
  state.visibleBlockEdgeCount = drawnEdges;

  for (const b of state.model.blocks) {
    if (!inView(b.rect)) continue;
    const pal = STATUS_COLORS[b.health] || STATUS_COLORS.green;
    const isSelected = state.selectedBlockIds.includes(b.id);
    const isHovered = state.hoveredBlockId === b.id;
    const dimByProblems = state.onlyProblems && b.health === "green";
    const dimBySpotlight = spotlightSet && !spotlightSet.has(b.id);
    const dimByZone = state.selectedZoneId && b.zone !== state.selectedZoneId;

    ctx.save();
    ctx.globalAlpha = dimByProblems || dimBySpotlight || dimByZone ? 0.15 : 1;
    ctx.fillStyle = pal.fill;
    ctx.strokeStyle = isSelected ? "#1d5fd6" : isHovered ? "#475569" : "#cbd5e1";
    ctx.lineWidth = isSelected ? 2.4 : 1.2;
    if (b.status === "planned") ctx.setLineDash([5, 3]);
    drawRoundedRect(ctx, b.rect.x, b.rect.y, b.rect.w, b.rect.h, 8);
    ctx.fill();
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.fillStyle = pal.border;
    drawRoundedRect(ctx, b.rect.x, b.rect.y, 5, b.rect.h, [8, 0, 0, 8]);
    ctx.fill();

    ctx.fillStyle = "#152232";
    ctx.font = "700 13px Segoe UI, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    ctx.fillText(fitText(ctx, b.id, b.rect.w - 58), b.rect.x + 12, b.rect.y + 10);

    if (b.port_code) {
      ctx.fillStyle = "#e8f0fe";
      ctx.strokeStyle = "#9bbaf6";
      ctx.lineWidth = 1;
      drawRoundedRect(ctx, b.rect.x + b.rect.w - 38, b.rect.y + 8, 30, 18, 5);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = "#1346a8";
      ctx.font = "700 10px Cascadia Code, Consolas, monospace";
      ctx.textAlign = "center";
      ctx.fillText(b.port_code, b.rect.x + b.rect.w - 23, b.rect.y + 11);
    } else {
      ctx.fillStyle = pal.border;
      ctx.beginPath();
      ctx.arc(b.rect.x + b.rect.w - 14, b.rect.y + 17, 4.5, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.textAlign = "left";
    ctx.fillStyle =
      b.max_file_lines > state.model.max_file_lines
        ? "#b91c1c"
        : b.max_file_lines * 10 >= state.model.max_file_lines * 9
          ? "#b45309"
          : "#52647a";
    ctx.font = "600 11px Segoe UI, sans-serif";
    const facadeIcon = b.facade ? " · 🔒" : "";
    const infoText = `${b.file_count} f · ${b.max_file_lines}/${state.model.max_file_lines}${facadeIcon}`;
    ctx.fillText(fitText(ctx, infoText, b.rect.w - 24), b.rect.x + 12, b.rect.y + 33);

    let px = b.rect.x + 12;
    const py = b.rect.y + 56;
    const shownPorts = (b.bus_ports || []).slice(0, 3);
    for (const code of shownPorts) {
      ctx.fillStyle = "#eef2f7";
      ctx.strokeStyle = "#cbd5e1";
      ctx.lineWidth = 1;
      drawRoundedRect(ctx, px, py, 26, 17, 4);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = "#334155";
      ctx.font = "700 10px Cascadia Code, Consolas, monospace";
      ctx.textAlign = "center";
      ctx.fillText(code, px + 13, py + 3);
      px += 30;
    }
    if ((b.bus_ports || []).length > 3) {
      ctx.fillStyle = "#64748b";
      ctx.font = "600 10px Segoe UI, sans-serif";
      ctx.textAlign = "left";
      ctx.fillText(`+${b.bus_ports.length - 3}`, px + 2, py + 3);
    }
    if (b.findings.length > 0) {
      ctx.fillStyle = pal.accent;
      ctx.font = "700 11px Segoe UI, sans-serif";
      ctx.textAlign = "right";
      ctx.fillText(`${b.findings.length} fynd`, b.rect.x + b.rect.w - 10, py + 2);
    }
    ctx.restore();
  }
}
