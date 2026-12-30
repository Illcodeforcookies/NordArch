export function edgeAnchorPoints(fb, tb) {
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

export function edgeCurveGeometry(fb, tb) {
  const { x1, y1, x2, y2, horizontal } = edgeAnchorPoints(fb, tb);
  const cx1 = horizontal ? (x1 + x2) * 0.5 : x1;
  const cy1 = horizontal ? y1 : (y1 + y2) * 0.5;
  const cx2 = horizontal ? (x1 + x2) * 0.5 : x2;
  const cy2 = horizontal ? y2 : (y1 + y2) * 0.5;
  const pt = cubicPoint({ x1, y1, cx1, cy1, cx2, cy2, x2, y2 }, 0.5);
  return { x1, y1, cx1, cy1, cx2, cy2, x2, y2, mx: pt.x, my: pt.y, horizontal };
}

function cubicPoint(g, t) {
  const m = 1 - t;
  return {
    x: m * m * m * g.x1 + 3 * m * m * t * g.cx1 + 3 * m * t * t * g.cx2 + t * t * t * g.x2,
    y: m * m * m * g.y1 + 3 * m * m * t * g.cy1 + 3 * m * t * t * g.cy2 + t * t * t * g.y2,
  };
}

function pointInRect(px, py, r, pad = 0) {
  return px >= r.x - pad && px <= r.x + r.w + pad && py >= r.y - pad && py <= r.y + r.h + pad;
}

function countCurveBlockHits(geom, blocks, excludeSet, pad = 5) {
  let hits = 0;
  for (let i = 1; i <= 23; i += 1) {
    const p = cubicPoint(geom, i / 24);
    for (const blk of blocks) {
      if (excludeSet.has(blk.id)) continue;
      if (pointInRect(p.x, p.y, blk.rect, pad)) {
        hits += 1;
        break;
      }
    }
  }
  return hits;
}

function countCurveHeaderHits(geom, zones, pad = 3) {
  let hits = 0;
  for (let i = 1; i <= 23; i += 1) {
    const p = cubicPoint(geom, i / 24);
    for (const z of zones) {
      const hdr = { x: z.rect.x, y: z.rect.y, w: z.rect.w, h: 36 };
      if (pointInRect(p.x, p.y, hdr, pad)) {
        hits += 1;
        break;
      }
    }
  }
  return hits;
}

function countCurveOtherZoneHits(geom, otherZones, pad = 2) {
  if (!otherZones.length) return 0;
  let hits = 0;
  for (let i = 1; i <= 23; i += 1) {
    const p = cubicPoint(geom, i / 24);
    for (const z of otherZones) {
      if (pointInRect(p.x, p.y, z.rect, pad)) {
        hits += 1;
        break;
      }
    }
  }
  return hits;
}

function approxArcLength(geom) {
  let len = 0;
  let prev = { x: geom.x1, y: geom.y1 };
  for (let i = 1; i <= 12; i += 1) {
    const next = cubicPoint(geom, i / 12);
    len += Math.hypot(next.x - prev.x, next.y - prev.y);
    prev = next;
  }
  return len;
}

function buildGeom(x1, y1, cx1, cy1, cx2, cy2, x2, y2, horizontal, arched = true) {
  const pt = cubicPoint({ x1, y1, cx1, cy1, cx2, cy2, x2, y2 }, 0.5);
  return { x1, y1, cx1, cy1, cx2, cy2, x2, y2, mx: pt.x, my: pt.y, horizontal, arched };
}

function collectCorridorObs(fb, tb, blocks, excludeSet) {
  const minX = Math.min(fb.x, tb.x) - 16;
  const maxX = Math.max(fb.x + fb.w, tb.x + tb.w) + 16;
  const minY = Math.min(fb.y, tb.y) - 16;
  const maxY = Math.max(fb.y + fb.h, tb.y + tb.h) + 16;
  const hit = [];
  for (const blk of blocks) {
    if (excludeSet.has(blk.id)) continue;
    const r = blk.rect;
    if (r.x < maxX && r.x + r.w > minX && r.y < maxY && r.y + r.h > minY) {
      hit.push(r);
    }
  }
  return hit;
}

export function computeRoutedEdgeGeometry(fb, tb, allBlocks, allZones, fromId, toId, laneIndex = 0) {
  const direct = edgeCurveGeometry(fb, tb);
  const excludeSet = new Set([fromId, toId]);
  const directHits = countCurveBlockHits(direct, allBlocks, excludeSet, 5);
  if (directHits === 0) return direct;

  const obs = collectCorridorObs(fb, tb, allBlocks, excludeSet);
  const obsMinX = obs.length ? Math.min(fb.x, tb.x, ...obs.map((r) => r.x)) : Math.min(fb.x, tb.x);
  const obsMaxX = obs.length ? Math.max(fb.x + fb.w, tb.x + tb.w, ...obs.map((r) => r.x + r.w)) : Math.max(fb.x + fb.w, tb.x + tb.w);
  const obsMinY = obs.length ? Math.min(fb.y, tb.y, ...obs.map((r) => r.y)) : Math.min(fb.y, tb.y);
  const obsMaxY = obs.length ? Math.max(fb.y + fb.h, tb.y + tb.h, ...obs.map((r) => r.y + r.h)) : Math.max(fb.y + fb.h, tb.y + tb.h);

  const fCx = fb.x + fb.w * 0.5;
  const tCx = tb.x + tb.w * 0.5;
  const fCy = fb.y + fb.h * 0.5;
  const tCy = tb.y + tb.h * 0.5;
  const dx = tCx - fCx;
  const lane = Math.max(0, laneIndex) * 16;

  const candidates = [];

  // 1. Top arch (clears zone header row cleanly).
  const topY0 = Math.min(fb.y, tb.y);
  const topZoneHdr = allZones.find((z) => obsMinY >= z.rect.y && obsMinY <= z.rect.y + z.rect.h);
  const topClearBase = topZoneHdr ? Math.min(topY0, topZoneHdr.rect.y) - 20 : topY0 - 46;
  const topApex = topClearBase - Math.min(28, Math.abs(dx) * 0.03) - lane;
  const topCtrl = (topApex - 0.125 * fb.y - 0.125 * tb.y) / 0.75;
  candidates.push(buildGeom(fCx, fb.y, fCx + dx * 0.08, topCtrl, tCx - dx * 0.08, topCtrl, tCx, tb.y, true));

  // 2. Bottom arch (clears lower cards cleanly while staying inside inter-layer highway).
  const botY1 = fb.y + fb.h;
  const botY2 = tb.y + tb.h;
  const botZone = allZones.find((z) => obsMaxY >= z.rect.y && obsMaxY <= z.rect.y + z.rect.h);
  const botClearBase = botZone ? Math.max(botY1, botY2, botZone.rect.y + botZone.rect.h) + 12 : obsMaxY + 26;
  const botApex = botClearBase + Math.min(12, Math.abs(dx) * 0.014) + Math.min(Math.max(0, laneIndex), 2) * 9;
  const botCtrl = (botApex - 0.125 * botY1 - 0.125 * botY2) / 0.75;
  candidates.push(buildGeom(fCx, botY1, fCx + dx * 0.08, botCtrl, tCx - dx * 0.08, botCtrl, tCx, botY2, true));

  // 3. Inter-row gap S-curve for blocks on different rows.
  if (Math.abs(fCy - tCy) > Math.max(fb.h, tb.h) * 0.9) {
    const gapY = (Math.max(fb.y, tb.y) + Math.min(fb.y + fb.h, tb.y + tb.h)) * 0.5;
    candidates.push(buildGeom(fCx, fCy < tCy ? fb.y + fb.h : fb.y, fCx, gapY, tCx, gapY, tCx, fCy < tCy ? tb.y : tb.y + tb.h, false));
  }

  // 4. Open vertical corridors between adjacent zones (e.g. schema -> analyzer).
  const zoneGaps = [];
  for (let i = 0; i < allZones.length; i += 1) {
    for (let j = i + 1; j < allZones.length; j += 1) {
      const a = allZones[i].rect;
      const b = allZones[j].rect;
      if (Math.max(a.y, b.y) >= Math.min(a.y + a.h, b.y + b.h)) continue;
      if (a.x + a.w < b.x - 16) zoneGaps.push((a.x + a.w + b.x) * 0.5);
      else if (b.x + b.w < a.x - 16) zoneGaps.push((b.x + b.w + a.x) * 0.5);
    }
  }
  for (const gapX of zoneGaps) {
    const x1 = gapX >= fCx ? fb.x + fb.w : fb.x;
    const x2 = gapX >= tCx ? tb.x + tb.w : tb.x;
    candidates.push(buildGeom(x1, fCy, gapX, fCy, gapX, tCy, x2, tCy, false));
    const yStart = fCy > tCy ? fb.y : fb.y + fb.h;
    const yEnd = fCy > tCy ? tb.y + tb.h : tb.y;
    candidates.push(buildGeom(fCx, yStart, gapX, yStart - (fCy > tCy ? 26 : -26), gapX, yEnd + (fCy > tCy ? 26 : -26), tCx, yEnd, false));
  }

  // 5. Left & right outer arches.
  const leftApex = obsMinX - 32 - lane;
  const leftCtrl = (leftApex - 0.125 * fb.x - 0.125 * tb.x) / 0.75;
  candidates.push(buildGeom(fb.x, fCy, leftCtrl, fCy, leftCtrl, tCy, tb.x, tCy, false));

  const rightX1 = fb.x + fb.w;
  const rightX2 = tb.x + tb.w;
  const rightApex = obsMaxX + 32 + lane;
  const rightCtrl = (rightApex - 0.125 * rightX1 - 0.125 * rightX2) / 0.75;
  candidates.push(buildGeom(rightX1, fCy, rightCtrl, fCy, rightCtrl, tCy, rightX2, tCy, false));

  // Score all candidates and choose the cleanest obstacle-free curve.
  const fbObj = allBlocks.find((b) => b.id === fromId);
  const tbObj = allBlocks.find((b) => b.id === toId);
  const ownZones = new Set([fbObj?.zone, tbObj?.zone].filter(Boolean));
  const otherZones = ownZones.size ? allZones.filter((z) => !ownZones.has(z.id)) : [];
  let best = direct;
  let bestScore = directHits * 10000 + countCurveOtherZoneHits(direct, otherZones) * 1200 + countCurveHeaderHits(direct, allZones) * 700 + approxArcLength(direct);
  for (const cand of candidates) {
    const bHits = countCurveBlockHits(cand, allBlocks, excludeSet, 5);
    const zHits = countCurveOtherZoneHits(cand, otherZones, 2);
    const hHits = countCurveHeaderHits(cand, allZones, 3);
    const len = approxArcLength(cand);
    const score = bHits * 10000 + zHits * 1200 + hHits * 700 + len;
    if (score < bestScore) {
      bestScore = score;
      best = cand;
    }
  }
  return best;
}

function rectsOverlapAny(rect, obstacles, pad = 2) {
  for (const o of obstacles) {
    if (
      rect.x < o.x + o.w + pad &&
      rect.x + rect.w > o.x - pad &&
      rect.y < o.y + o.h + pad &&
      rect.y + rect.h > o.y - pad
    ) {
      return true;
    }
  }
  return false;
}

export function placePillAvoidObstacles(geom, pillW, pillH, obstacles) {
  const candidates = [];
  if (geom.horizontal) {
    candidates.push(
      { x: geom.mx - pillW * 0.5, y: geom.my - pillH * 0.5 },
      { x: geom.mx - pillW * 0.5, y: geom.my - pillH - 4 },
      { x: geom.mx - pillW * 0.5, y: geom.my + 4 },
    );
  } else {
    candidates.push(
      { x: geom.mx + 14, y: geom.my - pillH * 0.5 },
      { x: geom.mx - pillW - 14, y: geom.my - pillH * 0.5 },
      { x: geom.mx - pillW * 0.5, y: geom.my - pillH * 0.5 },
    );
  }
  for (const t of [0.35, 0.65, 0.25, 0.75]) {
    const pt = cubicPoint(geom, t);
    candidates.push(
      { x: pt.x - pillW * 0.5, y: pt.y - pillH * 0.5 },
      { x: pt.x + 12, y: pt.y - pillH * 0.5 },
      { x: pt.x - pillW - 12, y: pt.y - pillH * 0.5 },
      { x: pt.x - pillW * 0.5, y: pt.y - pillH - 5 },
      { x: pt.x - pillW * 0.5, y: pt.y + 5 },
    );
  }
  for (const c of candidates) {
    const r = { x: c.x, y: c.y, w: pillW, h: pillH };
    if (!rectsOverlapAny(r, obstacles, 3)) {
      return r;
    }
  }
  return { x: candidates[0].x, y: candidates[0].y, w: pillW, h: pillH };
}
