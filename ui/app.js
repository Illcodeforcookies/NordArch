import { createActionController } from "./actions.js";
import { createMapCanvas } from "./canvas.js";
import { applyStaticTranslations, applyTheme, normalizeLang, normalizeTheme, statusGlyph, t } from "./i18n.js";
import { createLensHandlers, ghostBannerText, loadGhostDiffIntoState, renderLensStage } from "./lenses.js";
import { renderSidePanel } from "./panel.js";
import { copyTextToClipboard } from "./prompt.js";
import { createSpotlight } from "./spotlight.js";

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
  selectTheme: document.getElementById("select-theme"),
  btnGhost: document.getElementById("btn-ghost"),
  ghostRefGroup: document.getElementById("ghost-ref-group"),
  ghostBaseInput: document.getElementById("ghost-base-input"),
  btnGhostRefresh: document.getElementById("btn-ghost-refresh"),
  ghostBanner: document.getElementById("ghost-banner"),
  ghostBannerText: document.getElementById("ghost-banner-text"),
  canvasStage: document.getElementById("canvas-stage"),
  lensStage: document.getElementById("lens-stage"),
  lensBtns: [...document.querySelectorAll("[data-lens]")],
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
  actionBackdrop: document.getElementById("action-modal-backdrop"),
  actionModal: document.getElementById("action-modal"),
  toast: document.getElementById("toast"),
};

const appState = {
  model: null,
  lang: normalizeLang(safeLocalGet("nordarch.lang", "sv")),
  theme: normalizeTheme(safeLocalGet("nordarch.theme", "default")),
  zoomLevel: "city",
  activeLens: "map",
  onlyProblems: false,
  hideDetours: true,
  showDrift: false,
  showDocs: false,
  showGhost: false,
  ghostBaseRef: "main",
  ghostDiff: null,
  ghostError: null,
  matrixGapsOnly: false,
  catalogQuery: "",
  catalogZone: "",
  catalogHealth: "",
  selectedDocId: null,
  selectedBlockIds: [],
  selectedZoneId: null,
  spotlightPrimary: null,
  customIntent: null,
  toastTimer: null,
  lastCopiedPrompt: "",
};

function safeLocalGet(key, fallback) {
  try {
    return window.localStorage?.getItem(key) || fallback;
  } catch (err) {
    console.warn("localStorage read failed:", err);
    return fallback;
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
    appState.activeLens = "map";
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
  els.countDrift.textContent = String((m.unmapped_files || []).length + (m.proposals || []).length);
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
  if (els.selectTheme) els.selectTheme.value = appState.theme;
  els.btnGhost?.classList.toggle("active", appState.showGhost);
  els.btnGhost?.setAttribute("aria-pressed", String(appState.showGhost));
  els.ghostRefGroup?.classList.toggle("hidden", !appState.showGhost);
  for (const btn of els.lensBtns) {
    const active = btn.getAttribute("data-lens") === appState.activeLens;
    btn.classList.toggle("active", active);
  }
  const onMap = appState.activeLens === "map";
  els.canvasStage?.classList.toggle("hidden", !onMap);
  els.lensStage?.classList.toggle("hidden", onMap);

  if (appState.showGhost && els.ghostBanner && els.ghostBannerText) {
    els.ghostBanner.classList.remove("hidden");
    els.ghostBannerText.textContent = ghostBannerText(appState);
  } else {
    els.ghostBanner?.classList.add("hidden");
  }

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
    appState.activeLens = "map";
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
  onOpenDrift() {
    appState.showDocs = false;
    appState.showDrift = true;
    syncView();
  },
  onOpenNewBlock(defaultZoneId) {
    actions.openNewBlockModal(defaultZoneId);
  },
  onOpenNewMatrix(defaultOwnerId) {
    actions.openNewMatrixModal(defaultOwnerId);
  },
  onApproveDriftFile(path, block) {
    actions.approveDriftFile(path, block);
  },
  onRejectDriftFile(path) {
    actions.rejectDriftFile(path);
  },
  onApproveProposal(proposalId) {
    actions.approveProposal(proposalId);
  },
  onRejectProposal(proposalId) {
    actions.rejectProposal(proposalId);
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
    ghostDiff: appState.showGhost ? appState.ghostDiff : null,
  });
  if (appState.activeLens !== "map") {
    renderLensStage(
      els.lensStage,
      appState,
      createLensHandlers({ appState, panelHandlers, mapCanvas, actions, syncView, showToast }),
    );
  }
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

function setTheme(nextTheme) {
  const norm = normalizeTheme(nextTheme);
  appState.theme = norm;
  safeLocalSet("nordarch.theme", norm);
  syncView();
  const msgKey =
    norm === "colorblind"
      ? "theme.on"
      : norm === "dark"
      ? "theme.dark_toast"
      : norm === "high_contrast"
      ? "theme.high_contrast_toast"
      : "theme.default_toast";
  showToast(t(appState.lang, msgKey));
  persistLayout(true).catch((err) => console.warn("persist theme failed:", err));
}

function toggleTheme() {
  setTheme(appState.theme === "colorblind" ? "default" : "colorblind");
}

async function fetchGhostDiff() {
  await loadGhostDiffIntoState(appState, els.ghostBaseInput);
  syncView();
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

const actions = createActionController({
  backdrop: els.actionBackdrop,
  modal: els.actionModal,
  getModel: () => appState.model,
  getLang: () => appState.lang,
  showToast,
  async onMutated({ selectBlockId }) {
    if (selectBlockId) {
      appState.showDrift = false;
      appState.showDocs = false;
      appState.selectedBlockIds = [selectBlockId];
      appState.spotlightPrimary = selectBlockId;
      appState.customIntent = null;
    }
    await loadModel(true);
  },
});

const spotlight = createSpotlight({
  backdrop: els.spotlightBackdrop,
  input: els.spotlightInput,
  meta: els.spotlightMeta,
  results: els.spotlightResults,
  getModel: () => appState.model,
  getLang: () => appState.lang,
  onChoose(item) {
    if (item.kind === "doc") {
      appState.showDrift = false;
      appState.showDocs = true;
      appState.selectedDocId = item.id;
      syncView();
      return;
    }
    appState.activeLens = "map";
    appState.zoomLevel = "city";
    appState.showDrift = false;
    appState.showDocs = false;
    appState.selectedZoneId = null;
    appState.selectedBlockIds = [item.id];
    appState.spotlightPrimary = item.id;
    appState.customIntent = null;
    syncView();
  },
});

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
    if (model.git_base_ref) {
      appState.showGhost = true;
      appState.ghostBaseRef = model.git_base_ref;
      if (els.ghostBaseInput) els.ghostBaseInput.value = model.git_base_ref;
      fetchGhostDiff();
    }
  }
  mapCanvas.setModel(model, preserveCamera);
  if (appState.showGhost && preserveCamera) {
    fetchGhostDiff();
  }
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
els.selectTheme?.addEventListener("change", (ev) => setTheme(ev.target.value));
for (const btn of els.lensBtns) {
  btn.addEventListener("click", () => {
    appState.activeLens = btn.getAttribute("data-lens") || "map";
    syncView();
    if (appState.activeLens === "map") mapCanvas.fitAll();
  });
}
els.btnGhost?.addEventListener("click", () => {
  appState.showGhost = !appState.showGhost;
  if (appState.showGhost) {
    appState.activeLens = "map";
    fetchGhostDiff();
  } else {
    syncView();
  }
});
els.btnGhostRefresh?.addEventListener("click", () => {
  appState.showGhost = true;
  fetchGhostDiff();
});
els.btnLangSv.addEventListener("click", () => setLanguage("sv"));
els.btnLangEn.addEventListener("click", () => setLanguage("en"));
els.btnSearch.addEventListener("click", spotlight.open);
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

window.addEventListener("keydown", (ev) => {
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "k") {
    ev.preventDefault();
    spotlight.open();
  } else if (ev.key === "Escape") {
    if (actions.isOpen()) {
      actions.close();
    } else if (spotlight.isOpen()) {
      spotlight.close();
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
