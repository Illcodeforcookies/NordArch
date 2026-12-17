import { createMapCanvas } from "./canvas.js";
import { renderSidePanel } from "./panel.js";
import { copyTextToClipboard } from "./prompt.js";

const els = {
  projectName: document.getElementById("project-name"),
  readonlyBadge: document.getElementById("readonly-badge"),
  healthPill: document.getElementById("health-pill"),
  btnZoomSystem: document.getElementById("btn-zoom-system"),
  btnZoomCity: document.getElementById("btn-zoom-city"),
  countZones: document.getElementById("count-zones"),
  countBlocks: document.getElementById("count-blocks"),
  btnProblems: document.getElementById("btn-problems"),
  countProblems: document.getElementById("count-problems"),
  btnDetours: document.getElementById("btn-detours"),
  countRedundant: document.getElementById("count-redundant"),
  btnDrift: document.getElementById("btn-drift"),
  countDrift: document.getElementById("count-drift"),
  btnSearch: document.getElementById("btn-search"),
  btnFit: document.getElementById("btn-fit"),
  btnResetLayout: document.getElementById("btn-reset-layout"),
  btnZoomIn: document.getElementById("btn-zoom-in"),
  btnZoomOut: document.getElementById("btn-zoom-out"),
  btnZoom100: document.getElementById("btn-zoom-100"),
  stageBanner: document.getElementById("stage-banner"),
  stageBannerText: document.getElementById("stage-banner-text"),
  stageBannerClear: document.getElementById("stage-banner-clear"),
  sidePanel: document.getElementById("side-panel"),
  spotlightBackdrop: document.getElementById("spotlight-backdrop"),
  spotlightInput: document.getElementById("spotlight-input"),
  spotlightMeta: document.getElementById("spotlight-meta"),
  spotlightResults: document.getElementById("spotlight-results"),
  toast: document.getElementById("toast"),
};

const appState = {
  model: null,
  zoomLevel: "city",
  onlyProblems: false,
  hideDetours: true,
  showDrift: false,
  selectedBlockIds: [],
  selectedZoneId: null,
  spotlightPrimary: null,
  customIntent: null,
  spotlightMatches: [],
  spotlightIndex: 0,
  toastTimer: null,
  lastCopiedPrompt: "",
};

const mapCanvas = createMapCanvas(document.getElementById("map-canvas"), {
  onSelectBlock(blockId, additive) {
    if (!blockId) {
      appState.selectedBlockIds = [];
      appState.spotlightPrimary = null;
      appState.selectedZoneId = null;
      appState.customIntent = null;
      syncView();
      return;
    }
    appState.showDrift = false;
    appState.selectedZoneId = null;
    appState.spotlightPrimary = blockId;
    if (additive && appState.selectedBlockIds.length > 0) {
      const next = appState.selectedBlockIds.includes(blockId)
        ? appState.selectedBlockIds.filter((id) => id !== blockId)
        : [...appState.selectedBlockIds, blockId].slice(0, 3);
      appState.selectedBlockIds = next.length ? next : [blockId];
    } else {
      appState.selectedBlockIds = [blockId];
    }
    appState.customIntent = null;
    syncView();
  },
  onDrillZone(zoneId) {
    appState.zoomLevel = "city";
    appState.selectedZoneId = zoneId;
    appState.selectedBlockIds = [];
    appState.spotlightPrimary = null;
    syncView();
    mapCanvas.fitZone(zoneId);
  },
  onZoneMoved(zoneId, x, y) {
    saveZonePositions().catch((err) => showToast(`Kunde inte spara layout: ${err.message}`));
  },
});

function showToast(message) {
  if (!els.toast) return;
  els.toast.textContent = message;
  els.toast.classList.remove("hidden");
  clearTimeout(appState.toastTimer);
  appState.toastTimer = setTimeout(() => {
    els.toast.classList.add("hidden");
  }, 2600);
}

function updateTopbar() {
  const m = appState.model;
  if (!m) return;
  els.projectName.textContent = m.project;
  els.readonlyBadge.classList.toggle("hidden", !m.read_only);

  const problemCount = m.red_count + m.yellow_count;
  els.healthPill.className = `badge badge-health ${m.red_count > 0 ? "red" : m.yellow_count > 0 ? "yellow" : "green"}`;
  els.healthPill.textContent = m.red_count > 0 ? `${m.red_count} röda` : m.yellow_count > 0 ? `${m.yellow_count} gula` : "Grön";

  els.countZones.textContent = String(m.zones.length);
  els.countBlocks.textContent = String(m.block_count);
  els.countProblems.textContent = String(problemCount);
  els.countRedundant.textContent = String(m.redundant_edge_count);
  els.countDrift.textContent = String((m.unmapped_files || []).length);

  els.btnZoomSystem.classList.toggle("active", appState.zoomLevel === "system");
  els.btnZoomCity.classList.toggle("active", appState.zoomLevel === "city");
  els.btnProblems.classList.toggle("active", appState.onlyProblems);
  els.btnProblems.setAttribute("aria-pressed", String(appState.onlyProblems));
  els.btnProblems.classList.toggle("has-alert", m.red_count > 0);
  els.btnDetours.classList.toggle("active", appState.hideDetours);
  els.btnDetours.setAttribute("aria-pressed", String(appState.hideDetours));
  els.btnDrift.classList.toggle("active", appState.showDrift);
  els.btnDrift.setAttribute("aria-pressed", String(appState.showDrift));

  if (appState.spotlightPrimary) {
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = `1-hopps strålkastare: ${appState.spotlightPrimary}`;
  } else if (appState.selectedZoneId) {
    const z = m.zones.find((item) => item.id === appState.selectedZoneId);
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = `Zonfokus: ${z ? z.name : appState.selectedZoneId}`;
  } else {
    els.stageBanner.classList.add("hidden");
  }
}

const panelHandlers = {
  onSelectBlock(blockId) {
    if (!blockId) return;
    appState.zoomLevel = "city";
    appState.showDrift = false;
    appState.selectedZoneId = null;
    appState.selectedBlockIds = [blockId];
    appState.spotlightPrimary = blockId;
    appState.customIntent = null;
    syncView();
  },
  onCloseDrift() {
    appState.showDrift = false;
    syncView();
  },
  onIntentChange(text) {
    appState.customIntent = text;
  },
  async onCopyMission(promptText) {
    appState.lastCopiedPrompt = promptText;
    window.__NORDARCH_LAST_PROMPT__ = promptText;
    const ok = await copyTextToClipboard(promptText);
    showToast(ok ? "AI-uppdrag kopierat till urklipp" : "AI-uppdrag skapat (urklipp blockerat)");
  },
};

function syncView() {
  updateTopbar();
  mapCanvas.setViewOptions({
    zoomLevel: appState.zoomLevel,
    onlyProblems: appState.onlyProblems,
    hideDetours: appState.hideDetours,
    selectedBlockIds: appState.selectedBlockIds,
    selectedZoneId: appState.selectedZoneId,
    spotlightPrimary: appState.spotlightPrimary,
  });
  renderSidePanel(els.sidePanel, appState, panelHandlers);
}

async function saveZonePositions() {
  if (!appState.model) return;
  if (appState.model.read_only) {
    showToast("Skrivskyddat läge — kvartersflytt sparas bara lokalt i sessionen");
    return;
  }
  const zones = {};
  for (const z of appState.model.zones) {
    zones[z.id] = { x: z.rect.x, y: z.rect.y };
  }
  const res = await fetch("/api/layout", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ schema_version: 1, zones }),
  });
  if (!res.ok) {
    const err = await res.text();
    showToast(`Kunde inte spara layout: ${err}`);
    return;
  }
  const data = await res.json();
  showToast(data.saved ? "Layout sparad till docs/arch.layout.json" : "Layout uppdaterad");
}

async function resetLayout() {
  if (!appState.model) return;
  if (!appState.model.read_only) {
    const res = await fetch("/api/layout/reset", { method: "POST" });
    if (!res.ok) {
      showToast("Kunde inte återställa layout på disk");
      return;
    }
  }
  appState.selectedBlockIds = [];
  appState.selectedZoneId = null;
  appState.spotlightPrimary = null;
  appState.onlyProblems = false;
  appState.showDrift = false;
  await loadModel(false);
  showToast("Layout återställd");
}

function searchModel(query) {
  const q = query.trim().toLowerCase();
  const m = appState.model;
  if (!m) return [];
  const results = [];
  for (const b of m.blocks) {
    let score = 0;
    let hint = b.zone;
    if (!q) {
      score = b.health === "red" ? 90 : b.health === "yellow" ? 70 : 50;
    } else {
      const idLow = b.id.toLowerCase();
      if (idLow === q) score = 100;
      else if (idLow.startsWith(q)) score = 90;
      else if (idLow.includes(q)) score = 75;
      else if (b.summary.toLowerCase().includes(q)) score = 60;
      else if ((b.symbols || []).some((s) => s.toLowerCase().includes(q))) {
        score = 80;
        hint = `symbol i ${b.zone}`;
      } else if ((b.files || []).some((f) => f.path.toLowerCase().includes(q))) {
        score = 72;
        hint = `fil i ${b.zone}`;
      } else if ((b.tags || []).some((t) => t.toLowerCase().includes(q))) {
        score = 65;
        hint = `tagg i ${b.zone}`;
      }
    }
    if (score > 0) {
      results.push({ kind: "block", id: b.id, title: b.id, hint, health: b.health, score });
    }
  }
  results.sort((a, b) => b.score - a.score || a.id.localeCompare(b.id));
  return results.slice(0, 12);
}

function renderSpotlightList() {
  const t0 = performance.now();
  const matches = searchModel(els.spotlightInput.value);
  const ms = (performance.now() - t0).toFixed(2);
  appState.spotlightMatches = matches;
  if (appState.spotlightIndex >= matches.length) appState.spotlightIndex = 0;
  els.spotlightMeta.textContent = `${matches.length} träffar (${ms} ms)`;
  els.spotlightResults.innerHTML = "";
  matches.forEach((item, idx) => {
    const li = document.createElement("li");
    li.className = `spotlight-item${idx === appState.spotlightIndex ? " active" : ""}`;
    li.setAttribute("role", "option");
    const left = document.createElement("strong");
    left.textContent = item.title;
    const right = document.createElement("span");
    right.className = "panel-summary";
    right.textContent = item.hint;
    li.append(left, right);
    li.addEventListener("click", () => chooseSpotlightItem(item));
    els.spotlightResults.appendChild(li);
  });
}

function chooseSpotlightItem(item) {
  if (!item) return;
  closeSpotlight();
  appState.zoomLevel = "city";
  appState.showDrift = false;
  appState.selectedZoneId = null;
  appState.selectedBlockIds = [item.id];
  appState.spotlightPrimary = item.id;
  appState.customIntent = null;
  syncView();
}

function openSpotlight() {
  els.spotlightBackdrop.classList.remove("hidden");
  els.spotlightInput.value = "";
  appState.spotlightIndex = 0;
  renderSpotlightList();
  els.spotlightInput.focus();
}

function closeSpotlight() {
  els.spotlightBackdrop.classList.add("hidden");
}

async function loadModel(preserveCamera = false) {
  let model = null;
  if (!preserveCamera) {
    const bootEl = document.getElementById("nordarch-boot");
    if (bootEl) {
      model = JSON.parse(bootEl.textContent || "null");
      bootEl.remove();
    }
  }
  if (!model) {
    const res = await fetch("/api/model", { cache: "no-store" });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status} från /api/model`);
    }
    model = await res.json();
  }
  appState.model = model;
  if (!preserveCamera) {
    appState.zoomLevel = model.default_zoom === "system" ? "system" : "city";
  }
  mapCanvas.setModel(model, preserveCamera);
  syncView();
}

els.btnZoomSystem.addEventListener("click", () => {
  appState.zoomLevel = "system";
  appState.selectedZoneId = null;
  syncView();
  mapCanvas.fitAll();
});
els.btnZoomCity.addEventListener("click", () => {
  appState.zoomLevel = "city";
  syncView();
  mapCanvas.fitAll();
});
els.btnProblems.addEventListener("click", () => {
  appState.onlyProblems = !appState.onlyProblems;
  syncView();
});
els.btnDetours.addEventListener("click", () => {
  appState.hideDetours = !appState.hideDetours;
  syncView();
});
els.btnDrift.addEventListener("click", () => {
  appState.showDrift = !appState.showDrift;
  syncView();
});
els.btnSearch.addEventListener("click", openSpotlight);
els.btnFit.addEventListener("click", () => mapCanvas.fitAll());
els.btnResetLayout.addEventListener("click", resetLayout);
els.btnZoomIn.addEventListener("click", () => mapCanvas.zoomBy(1.2));
els.btnZoomOut.addEventListener("click", () => mapCanvas.zoomBy(0.84));
els.btnZoom100.addEventListener("click", () => mapCanvas.resetCamera100());
els.stageBannerClear.addEventListener("click", () => {
  appState.selectedBlockIds = [];
  appState.selectedZoneId = null;
  appState.spotlightPrimary = null;
  syncView();
});
els.spotlightBackdrop.addEventListener("click", (ev) => {
  if (ev.target === els.spotlightBackdrop) closeSpotlight();
});
els.spotlightInput.addEventListener("input", () => {
  appState.spotlightIndex = 0;
  renderSpotlightList();
});
els.spotlightInput.addEventListener("keydown", (ev) => {
  if (ev.key === "ArrowDown") {
    ev.preventDefault();
    if (appState.spotlightMatches.length > 0) {
      appState.spotlightIndex = (appState.spotlightIndex + 1) % appState.spotlightMatches.length;
      renderSpotlightList();
    }
  } else if (ev.key === "ArrowUp") {
    ev.preventDefault();
    if (appState.spotlightMatches.length > 0) {
      appState.spotlightIndex =
        (appState.spotlightIndex - 1 + appState.spotlightMatches.length) % appState.spotlightMatches.length;
      renderSpotlightList();
    }
  } else if (ev.key === "Enter") {
    ev.preventDefault();
    chooseSpotlightItem(appState.spotlightMatches[appState.spotlightIndex]);
  } else if (ev.key === "Escape") {
    ev.preventDefault();
    closeSpotlight();
  }
});

window.addEventListener("keydown", (ev) => {
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "k") {
    ev.preventDefault();
    openSpotlight();
  } else if (ev.key === "Escape") {
    if (!els.spotlightBackdrop.classList.contains("hidden")) {
      closeSpotlight();
    } else if (appState.spotlightPrimary || appState.selectedZoneId || appState.selectedBlockIds.length) {
      appState.selectedBlockIds = [];
      appState.selectedZoneId = null;
      appState.spotlightPrimary = null;
      syncView();
    }
  }
});

loadModel(false).catch((err) => {
  console.error("Kunde inte ladda NordArch UI:", err);
  els.sidePanel.textContent = `Fel vid laddning av modell: ${err.message}`;
});
