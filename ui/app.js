import { createMapCanvas } from "./canvas.js";
import { applyStaticTranslations, applyTheme, normalizeLang, normalizeTheme, statusGlyph, t } from "./i18n.js";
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
  btnDocs: document.getElementById("btn-docs"),
  countDocs: document.getElementById("count-docs"),
  btnSearch: document.getElementById("btn-search"),
  btnFit: document.getElementById("btn-fit"),
  btnResetLayout: document.getElementById("btn-reset-layout"),
  btnTheme: document.getElementById("btn-theme"),
  btnLangSv: document.getElementById("btn-lang-sv"),
  btnLangEn: document.getElementById("btn-lang-en"),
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
  lang: normalizeLang(safeLocalGet("nordarch.lang")),
  theme: normalizeTheme(safeLocalGet("nordarch.theme")),
  zoomLevel: "city",
  onlyProblems: false,
  hideDetours: true,
  showDrift: false,
  showDocs: false,
  selectedDocId: null,
  selectedBlockIds: [],
  selectedZoneId: null,
  spotlightPrimary: null,
  customIntent: null,
  spotlightMatches: [],
  spotlightIndex: 0,
  toastTimer: null,
  lastCopiedPrompt: "",
};

function safeLocalGet(key) {
  try {
    return window.localStorage?.getItem(key) || "sv";
  } catch (err) {
    console.warn("localStorage read failed:", err);
    return "sv";
  }
}

function safeLocalSet(key, val) {
  try {
    window.localStorage?.setItem(key, val);
  } catch (err) {
    console.warn("localStorage write failed:", err);
  }
}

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
    appState.showDocs = false;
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
  onZoneMoved() {
    persistLayout(false).catch((err) => showToast(`Layout error: ${err.message}`));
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
  const lang = appState.lang;
  els.projectName.textContent = m.project;
  els.readonlyBadge.classList.toggle("hidden", !m.read_only);

  const problemCount = m.red_count + m.yellow_count;
  els.healthPill.className = `badge badge-health ${m.red_count > 0 ? "red" : m.yellow_count > 0 ? "yellow" : "green"}`;
  els.healthPill.textContent =
    m.red_count > 0
      ? `${statusGlyph("red", "active")} ${t(lang, "health.red_n", { n: m.red_count })}`
      : m.yellow_count > 0
      ? `${statusGlyph("yellow", "active")} ${t(lang, "health.yellow_n", { n: m.yellow_count })}`
      : `${statusGlyph("green", "active")} ${t(lang, "health.green")}`;

  els.countZones.textContent = String(m.zones.length);
  els.countBlocks.textContent = String(m.block_count);
  els.countProblems.textContent = String(problemCount);
  els.countRedundant.textContent = String(m.redundant_edge_count);
  els.countDrift.textContent = String((m.unmapped_files || []).length);
  els.countDocs.textContent = String((m.docs || []).length);

  els.btnZoomSystem.classList.toggle("active", appState.zoomLevel === "system");
  els.btnZoomCity.classList.toggle("active", appState.zoomLevel === "city");
  els.btnProblems.classList.toggle("active", appState.onlyProblems);
  els.btnProblems.setAttribute("aria-pressed", String(appState.onlyProblems));
  els.btnProblems.classList.toggle("has-alert", m.red_count > 0);
  els.btnDetours.classList.toggle("active", appState.hideDetours);
  els.btnDetours.setAttribute("aria-pressed", String(appState.hideDetours));
  els.btnDrift.classList.toggle("active", appState.showDrift);
  els.btnDrift.setAttribute("aria-pressed", String(appState.showDrift));
  els.btnDocs.classList.toggle("active", appState.showDocs);
  els.btnDocs.setAttribute("aria-pressed", String(appState.showDocs));
  els.btnTheme.classList.toggle("active", appState.theme === "colorblind");
  els.btnTheme.setAttribute("aria-pressed", String(appState.theme === "colorblind"));
  els.btnLangSv.classList.toggle("active", lang === "sv");
  els.btnLangEn.classList.toggle("active", lang === "en");

  if (appState.spotlightPrimary) {
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = t(lang, "banner.spotlight", { id: appState.spotlightPrimary });
  } else if (appState.selectedZoneId) {
    const z = m.zones.find((item) => item.id === appState.selectedZoneId);
    els.stageBanner.classList.remove("hidden");
    els.stageBannerText.textContent = t(lang, "banner.zone", { name: z ? z.name : appState.selectedZoneId });
  } else {
    els.stageBanner.classList.add("hidden");
  }
}

const panelHandlers = {
  onSelectBlock(blockId) {
    if (!blockId) return;
    appState.zoomLevel = "city";
    appState.showDrift = false;
    appState.showDocs = false;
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
  onOpenDoc(docId) {
    appState.showDrift = false;
    appState.showDocs = true;
    appState.selectedDocId = docId || null;
    syncView();
  },
  onCloseDocs() {
    appState.showDocs = false;
    syncView();
  },
  onIntentChange(text) {
    appState.customIntent = text;
  },
  async onCopyMission(promptText) {
    appState.lastCopiedPrompt = promptText;
    window.__NORDARCH_LAST_PROMPT__ = promptText;
    const ok = await copyTextToClipboard(promptText);
    showToast(t(appState.lang, ok ? "mission.copied" : "mission.blocked"));
  },
};

function syncView() {
  applyTheme(appState.theme);
  applyStaticTranslations(appState.lang);
  updateTopbar();
  mapCanvas.setViewOptions({
    zoomLevel: appState.zoomLevel,
    onlyProblems: appState.onlyProblems,
    hideDetours: appState.hideDetours,
    theme: appState.theme,
    lang: appState.lang,
    selectedBlockIds: appState.selectedBlockIds,
    selectedZoneId: appState.selectedZoneId,
    spotlightPrimary: appState.spotlightPrimary,
  });
  renderSidePanel(els.sidePanel, appState, panelHandlers);
}

async function persistLayout(silentReadOnly = false) {
  if (!appState.model) return;
  if (appState.model.read_only) {
    if (!silentReadOnly) {
      showToast(t(appState.lang, "layout.readonly_toast"));
    }
    return;
  }
  const zones = {};
  for (const z of appState.model.zones) {
    zones[z.id] = { x: z.rect.x, y: z.rect.y };
  }
  const res = await fetch("/api/layout", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ schema_version: 1, lang: appState.lang, theme: appState.theme, zones }),
  });
  if (!res.ok) {
    const err = await res.text();
    showToast(`Layout error: ${err}`);
    return;
  }
  const data = await res.json();
  if (!silentReadOnly) {
    showToast(t(appState.lang, data.saved ? "layout.saved" : "layout.updated"));
  }
}

function toggleTheme() {
  appState.theme = appState.theme === "colorblind" ? "default" : "colorblind";
  safeLocalSet("nordarch.theme", appState.theme);
  syncView();
  showToast(t(appState.lang, appState.theme === "colorblind" ? "theme.on" : "theme.off"));
  persistLayout(true).catch((err) => console.warn("persist theme failed:", err));
}

function setLanguage(nextLang) {
  const norm = normalizeLang(nextLang);
  if (appState.lang === norm) return;
  appState.lang = norm;
  safeLocalSet("nordarch.lang", norm);
  syncView();
  showToast(t(norm, "lang.saved"));
  persistLayout(true).catch((err) => console.warn("persist lang failed:", err));
}

async function resetLayout() {
  if (!appState.model) return;
  if (!appState.model.read_only) {
    const res = await fetch("/api/layout/reset", { method: "POST" });
    if (!res.ok) {
      showToast(t(appState.lang, "layout.reset_err"));
      return;
    }
  }
  appState.selectedBlockIds = [];
  appState.selectedZoneId = null;
  appState.spotlightPrimary = null;
  appState.onlyProblems = false;
  appState.showDrift = false;
  appState.showDocs = false;
  await loadModel(false);
  showToast(t(appState.lang, "layout.reset_ok"));
}

function searchModel(query) {
  const q = query.trim().toLowerCase();
  const m = appState.model;
  const lang = appState.lang;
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
        hint = t(lang, "spotlight.hint.sym", { zone: b.zone });
      } else if ((b.files || []).some((f) => f.path.toLowerCase().includes(q))) {
        score = 72;
        hint = t(lang, "spotlight.hint.file", { zone: b.zone });
      } else if ((b.tags || []).some((tg) => tg.toLowerCase().includes(q))) {
        score = 65;
        hint = t(lang, "spotlight.hint.tag", { zone: b.zone });
      }
    }
    if (score > 0) {
      results.push({ kind: "block", id: b.id, title: b.id, hint, health: b.health, score });
    }
  }
  for (const d of m.docs || []) {
    let score = 0;
    if (!q) {
      score = 40;
    } else {
      const idLow = d.id.toLowerCase();
      const titleLow = d.title.toLowerCase();
      if (idLow === q || titleLow === q) score = 96;
      else if (titleLow.startsWith(q) || idLow.startsWith(q)) score = 88;
      else if (titleLow.includes(q) || idLow.includes(q) || d.path.toLowerCase().includes(q)) score = 76;
      else if ((d.headings || []).some((h) => h.toLowerCase().includes(q))) score = 74;
      else if (d.summary.toLowerCase().includes(q)) score = 62;
      else if ((d.tags || []).some((tg) => tg.toLowerCase().includes(q))) score = 58;
    }
    if (score > 0) {
      results.push({
        kind: "doc",
        id: d.id,
        title: d.title,
        hint: t(lang, "spotlight.hint.doc", { path: d.path }),
        score,
      });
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
  els.spotlightMeta.textContent = t(appState.lang, "spotlight.meta", { count: matches.length, ms });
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
  if (item.kind === "doc") {
    appState.showDrift = false;
    appState.showDocs = true;
    appState.selectedDocId = item.id;
    syncView();
    return;
  }
  appState.zoomLevel = "city";
  appState.showDrift = false;
  appState.showDocs = false;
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
    if (!res.ok) throw new Error(`HTTP ${res.status} /api/model`);
    model = await res.json();
  }
  appState.model = model;
  if (model.lang) {
    appState.lang = normalizeLang(model.lang);
    safeLocalSet("nordarch.lang", appState.lang);
  }
  if (model.theme) {
    appState.theme = normalizeTheme(model.theme);
    safeLocalSet("nordarch.theme", appState.theme);
  }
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
  if (appState.showDrift) appState.showDocs = false;
  syncView();
});
els.btnDocs.addEventListener("click", () => {
  appState.showDocs = !appState.showDocs;
  if (appState.showDocs) appState.showDrift = false;
  syncView();
});
els.btnTheme.addEventListener("click", toggleTheme);
els.btnLangSv.addEventListener("click", () => setLanguage("sv"));
els.btnLangEn.addEventListener("click", () => setLanguage("en"));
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
  els.sidePanel.textContent = `Load error: ${err.message}`;
});
