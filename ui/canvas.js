import { drawCityView, drawSystemView, rectsOverlap } from "./canvas_draw.js";

export function createMapCanvas(canvas, handlers) {
  const ctx = canvas.getContext("2d");
  const state = {
    model: null,
    blocksById: new Map(),
    zonesById: new Map(),
    blocksByZone: new Map(),
    zoomLevel: "city",
    onlyProblems: false,
    hideDetours: true,
    theme: "default",
    lang: "sv",
    selectedBlockIds: [],
    selectedZoneId: null,
    spotlightPrimary: null,
    spotlightSet: null,
    hoveredBlockId: null,
    ghostDiff: null,
    camera: { x: 0, y: 0, scale: 1 },
    drag: null,
    rafPending: false,
    lastFrameMs: 0,
    firstPaintMs: null,
    visibleBlockEdgeCount: 0,
  };

  function worldToLocal(wx, wy) {
    return {
      x: wx * state.camera.scale + state.camera.x,
      y: wy * state.camera.scale + state.camera.y,
    };
  }

  function localToWorld(lx, ly) {
    return {
      x: (lx - state.camera.x) / state.camera.scale,
      y: (ly - state.camera.y) / state.camera.scale,
    };
  }

  function computeSpotlightSet(primaryId) {
    if (!primaryId) return null;
    const blk = state.blocksById.get(primaryId);
    if (!blk) return null;
    const set = new Set([primaryId]);
    for (const c of blk.callers || []) set.add(c);
    for (const d of blk.dependencies || []) set.add(d);
    return set;
  }

  function requestDraw() {
    if (state.rafPending) return;
    state.rafPending = true;
    requestAnimationFrame(() => {
      state.rafPending = false;
      drawNow();
    });
  }

  function fitToRect(bounds, padding = 44, immediate = false) {
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height || !bounds) return;
    const bw = Math.max(1, bounds.w);
    const bh = Math.max(1, bounds.h);
    const sx = (rect.width - padding * 2) / bw;
    const sy = (rect.height - padding * 2) / bh;
    const scale = Math.max(0.15, Math.min(1.25, Math.min(sx, sy)));
    state.camera.scale = scale;
    state.camera.x = (rect.width - bw * scale) * 0.5 - bounds.x * scale;
    state.camera.y = (rect.height - bh * scale) * 0.5 - bounds.y * scale;
    if (immediate) {
      drawNow();
    } else {
      requestDraw();
    }
  }

  function computeModelBounds() {
    if (!state.model || state.model.zones.length === 0) {
      return { x: 0, y: 0, w: 800, h: 500 };
    }
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const z of state.model.zones) {
      minX = Math.min(minX, z.rect.x);
      minY = Math.min(minY, z.rect.y);
      maxX = Math.max(maxX, z.rect.x + z.rect.w);
      maxY = Math.max(maxY, z.rect.y + z.rect.h);
    }
    return { x: minX, y: minY, w: maxX - minX, h: maxY - minY };
  }

  function drawNow() {
    const t0 = performance.now();
    const cssRect = canvas.getBoundingClientRect();
    if (!cssRect.width || !cssRect.height) return;
    const dpr = window.devicePixelRatio || 1;
    const targetW = Math.round(cssRect.width * dpr);
    const targetH = Math.round(cssRect.height * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, cssRect.width, cssRect.height);

    if (!state.model) {
      state.lastFrameMs = performance.now() - t0;
      return;
    }

    const viewLeft = -state.camera.x / state.camera.scale - 80;
    const viewTop = -state.camera.y / state.camera.scale - 80;
    const viewRight = (cssRect.width - state.camera.x) / state.camera.scale + 80;
    const viewBottom = (cssRect.height - state.camera.y) / state.camera.scale + 80;
    const inView = (r) =>
      r.x + r.w >= viewLeft && r.x <= viewRight && r.y + r.h >= viewTop && r.y <= viewBottom;

    ctx.save();
    ctx.translate(state.camera.x, state.camera.y);
    ctx.scale(state.camera.scale, state.camera.scale);

    if (state.zoomLevel === "system") {
      drawSystemView(ctx, state, inView);
    } else {
      drawCityView(ctx, state, inView);
    }

    ctx.restore();
    state.lastFrameMs = Math.max(0.01, performance.now() - t0);
    if (state.firstPaintMs === null && state.model.blocks.length > 0) {
      state.firstPaintMs = Math.round(performance.now() * 10) / 10;
    }
  }

  function hitTestBlock(wx, wy) {
    for (let i = state.model.blocks.length - 1; i >= 0; i -= 1) {
      const r = state.model.blocks[i].rect;
      if (wx >= r.x && wx <= r.x + r.w && wy >= r.y && wy <= r.y + r.h) {
        return state.model.blocks[i];
      }
    }
    return null;
  }

  function hitTestZone(wx, wy, headerOnly) {
    for (let i = state.model.zones.length - 1; i >= 0; i -= 1) {
      const z = state.model.zones[i];
      const maxY = headerOnly ? z.rect.y + 44 : z.rect.y + z.rect.h;
      if (wx >= z.rect.x && wx <= z.rect.x + z.rect.w && wy >= z.rect.y && wy <= maxY) {
        return z;
      }
    }
    return null;
  }

  canvas.addEventListener("pointerdown", (ev) => {
    if (!state.model) return;
    const rect = canvas.getBoundingClientRect();
    const w = localToWorld(ev.clientX - rect.left, ev.clientY - rect.top);

    if (state.zoomLevel === "city") {
      const blk = hitTestBlock(w.x, w.y);
      if (blk) {
        handlers.onSelectBlock(blk.id, ev.shiftKey);
        return;
      }
      const zoneHeader = hitTestZone(w.x, w.y, true);
      if (zoneHeader) {
        state.drag = {
          kind: "zone",
          zoneId: zoneHeader.id,
          startX: w.x,
          startY: w.y,
          origX: zoneHeader.rect.x,
          origY: zoneHeader.rect.y,
          moved: false,
        };
        canvas.setPointerCapture(ev.pointerId);
        return;
      }
    }

    state.drag = {
      kind: "pan",
      startClientX: ev.clientX,
      startClientY: ev.clientY,
      origCamX: state.camera.x,
      origCamY: state.camera.y,
      moved: false,
      worldX: w.x,
      worldY: w.y,
    };
    canvas.setPointerCapture(ev.pointerId);
  });

  canvas.addEventListener("pointermove", (ev) => {
    if (!state.model) return;
    const rect = canvas.getBoundingClientRect();
    const w = localToWorld(ev.clientX - rect.left, ev.clientY - rect.top);

    if (state.drag?.kind === "zone") {
      const dx = w.x - state.drag.startX;
      const dy = w.y - state.drag.startY;
      if (Math.hypot(dx, dy) > 2) state.drag.moved = true;
      const z = state.zonesById.get(state.drag.zoneId);
      if (z) {
        z.rect.x = Math.round(state.drag.origX + dx);
        z.rect.y = Math.round(state.drag.origY + dy);
        for (const blk of state.blocksByZone.get(z.id) || []) {
          blk.rect.x = z.rect.x + blk.rel_x;
          blk.rect.y = z.rect.y + blk.rel_y;
        }
        requestDraw();
      }
      return;
    }

    if (state.drag?.kind === "pan") {
      const dx = ev.clientX - state.drag.startClientX;
      const dy = ev.clientY - state.drag.startClientY;
      if (Math.hypot(dx, dy) > 3) state.drag.moved = true;
      state.camera.x = state.drag.origCamX + dx;
      state.camera.y = state.drag.origCamY + dy;
      requestDraw();
      return;
    }

    if (state.zoomLevel === "city") {
      const blk = hitTestBlock(w.x, w.y);
      const nextHover = blk ? blk.id : null;
      if (nextHover !== state.hoveredBlockId) {
        state.hoveredBlockId = nextHover;
        requestDraw();
      }
      canvas.style.cursor = blk ? "pointer" : hitTestZone(w.x, w.y, true) ? "grab" : "default";
    } else {
      const z = hitTestZone(w.x, w.y, false);
      canvas.style.cursor = z ? "pointer" : "default";
    }
  });

  canvas.addEventListener("pointerup", () => {
    if (!state.drag) return;
    const d = state.drag;
    state.drag = null;
    if (d.kind === "zone" && d.moved) {
      const z = state.zonesById.get(d.zoneId);
      if (z) handlers.onZoneMoved(z.id, z.rect.x, z.rect.y);
    } else if (d.kind === "pan" && !d.moved) {
      if (state.zoomLevel === "system") {
        const z = hitTestZone(d.worldX, d.worldY, false);
        if (z) {
          handlers.onDrillZone(z.id);
          return;
        }
      }
      handlers.onSelectBlock(null, false);
    }
  });

  canvas.addEventListener("pointercancel", () => {
    state.drag = null;
  });

  canvas.addEventListener(
    "wheel",
    (ev) => {
      ev.preventDefault();
      const rect = canvas.getBoundingClientRect();
      const lx = ev.clientX - rect.left;
      const ly = ev.clientY - rect.top;
      const factor = ev.deltaY < 0 ? 1.12 : 0.89;
      const nextScale = Math.max(0.15, Math.min(2.4, state.camera.scale * factor));
      const ratio = nextScale / state.camera.scale;
      state.camera.x = lx - (lx - state.camera.x) * ratio;
      state.camera.y = ly - (ly - state.camera.y) * ratio;
      state.camera.scale = nextScale;
      requestDraw();
    },
    { passive: false }
  );

  window.addEventListener("resize", requestDraw);

  window.__NORDARCH_DEBUG__ = {
    getSnapshot() {
      const zones = state.model?.zones || [];
      const blocks = state.model?.blocks || [];
      let zoneOverlaps = 0;
      for (let i = 0; i < zones.length; i += 1) {
        for (let j = i + 1; j < zones.length; j += 1) {
          if (rectsOverlap(zones[i].rect, zones[j].rect)) zoneOverlaps += 1;
        }
      }
      let blockOverlaps = 0;
      for (let i = 0; i < blocks.length; i += 1) {
        for (let j = i + 1; j < blocks.length; j += 1) {
          if (rectsOverlap(blocks[i].rect, blocks[j].rect)) blockOverlaps += 1;
        }
      }
      return {
        project: state.model?.project || null,
        zoomLevel: state.zoomLevel,
        onlyProblems: state.onlyProblems,
        hideDetours: state.hideDetours,
        theme: state.theme,
        selectedBlockIds: [...state.selectedBlockIds],
        selectedZoneId: state.selectedZoneId,
        spotlightPrimary: state.spotlightPrimary,
        camera: { ...state.camera },
        ghostActive: Boolean(state.ghostDiff),
        scale: state.camera.scale,
        lastFrameMs: state.lastFrameMs,
        firstPaintMs: state.firstPaintMs,
        visibleBlockEdgeCount: state.visibleBlockEdgeCount,
        zoneOverlaps,
        blockOverlaps,
        zones: zones.map((z) => ({ id: z.id, rect: { ...z.rect } })),
        blocks: blocks.map((b) => ({ id: b.id, zone: b.zone, health: b.health, rect: { ...b.rect } })),
      };
    },
    worldToClient(wx, wy) {
      const rect = canvas.getBoundingClientRect();
      const pt = worldToLocal(wx, wy);
      return { x: rect.left + pt.x, y: rect.top + pt.y };
    },
    panBy(dx, dy) {
      state.camera.x += dx;
      state.camera.y += dy;
      requestDraw();
    },
    renderNow: drawNow,
  };

  return {
    setModel(model, preserveCamera = false) {
      state.model = model;
      state.blocksById = new Map(model.blocks.map((b) => [b.id, b]));
      state.zonesById = new Map(model.zones.map((z) => [z.id, z]));
      state.blocksByZone = new Map();
      for (const b of model.blocks) {
        const list = state.blocksByZone.get(b.zone) || [];
        list.push(b);
        state.blocksByZone.set(b.zone, list);
      }
      if (!preserveCamera) {
        state.zoomLevel = model.default_zoom === "system" ? "system" : "city";
        fitToRect(computeModelBounds(), 44, true);
      } else {
        const bounds = computeModelBounds();
        const rect = canvas.getBoundingClientRect();
        const p1 = worldToLocal(bounds.x, bounds.y);
        const p2 = worldToLocal(bounds.x + bounds.w, bounds.y + bounds.h);
        if (rect.width > 0 && rect.height > 0 && (p2.x < 20 || p1.x > rect.width - 20 || p2.y < 20 || p1.y > rect.height - 20)) {
          fitToRect(bounds, 44, true);
        } else {
          requestDraw();
        }
      }
    },
    setViewOptions({ zoomLevel, onlyProblems, hideDetours, theme, lang, selectedBlockIds, selectedZoneId, spotlightPrimary, ghostDiff }) {
      if (zoomLevel !== undefined) state.zoomLevel = zoomLevel;
      if (onlyProblems !== undefined) state.onlyProblems = onlyProblems;
      if (hideDetours !== undefined) state.hideDetours = hideDetours;
      if (theme !== undefined) state.theme = theme;
      if (lang !== undefined) state.lang = lang;
      if (selectedBlockIds !== undefined) state.selectedBlockIds = selectedBlockIds;
      if (selectedZoneId !== undefined) state.selectedZoneId = selectedZoneId;
      if (ghostDiff !== undefined) state.ghostDiff = ghostDiff;
      if (spotlightPrimary !== undefined) {
        state.spotlightPrimary = spotlightPrimary;
        state.spotlightSet = computeSpotlightSet(spotlightPrimary);
      }
      requestDraw();
    },
    fitAll() {
      fitToRect(computeModelBounds());
    },
    fitZone(zoneId) {
      const z = state.zonesById.get(zoneId);
      if (z) fitToRect(z.rect, 60);
    },
    zoomBy(factor) {
      const rect = canvas.getBoundingClientRect();
      const cx = rect.width * 0.5;
      const cy = rect.height * 0.5;
      const nextScale = Math.max(0.15, Math.min(2.4, state.camera.scale * factor));
      const ratio = nextScale / state.camera.scale;
      state.camera.x = cx - (cx - state.camera.x) * ratio;
      state.camera.y = cy - (cy - state.camera.y) * ratio;
      state.camera.scale = nextScale;
      requestDraw();
    },
    resetCamera100() {
      state.camera.scale = 1;
      state.camera.x = 24;
      state.camera.y = 24;
      requestDraw();
    },
  };
}
