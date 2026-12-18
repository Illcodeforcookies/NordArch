import { createActionController } from "./actions.js";
import { createMapCanvas } from "./canvas.js";
import { ensureBlockContractsState, refreshOpenContractViews, toggleSymbolRefsState } from "./contracts.js";
import { exportCanvasPng, exportModelSvg } from "./export.js";
import { applyStaticTranslations, applyTheme, normalizeLang, normalizeTheme, t } from "./i18n.js";
import { createLensHandlers, loadGhostDiffIntoState, renderLensStage, updateTopbarView } from "./lenses.js";
import { copyLocation, createLiveController, openInEditor } from "./live.js";
import { renderSidePanel } from "./panel.js";
import { openLegendModal } from "./panel_views.js";
import { createPrefsController, safeLocalGet, safeLocalSet } from "./prefs.js";
import { createProjectSwitcher } from "./project_modal.js";
import { copyTextToClipboard } from "./prompt.js";
import { createSpotlight } from "./spotlight.js";

const byId = (id) => document.getElementById(id);
const els = {
  projectName: byId("project-name"), selectProject: byId("select-project"), btnOpenProject: byId("btn-open-project"), btnActivateProject: byId("btn-activate-project"), readonlyBadge: byId("readonly-badge"), healthPill: byId("health-pill"),
  btnZoomSystem: byId("btn-zoom-system"), btnZoomCity: byId("btn-zoom-city"),
  countZones: byId("count-zones"), countBlocks: byId("count-blocks"),
  btnProblems: byId("btn-problems"), countProblems: byId("count-problems"),
  btnDetours: byId("btn-detours"), countRedundant: byId("count-redundant"),
  btnDrift: byId("btn-drift"), countDrift: byId("count-drift"),
  btnDocs: byId("btn-docs"), countDocs: byId("count-docs"), btnTrend: byId("btn-trend"),
  btnExportPng: byId("btn-export-png"), btnExportSvg: byId("btn-export-svg"),
  btnSearch: byId("btn-search"), btnFit: byId("btn-fit"), btnLive: byId("btn-live"), btnLegendHelp: byId("btn-legend-help"),
  btnResetLayout: byId("btn-reset-layout"), btnTheme: byId("btn-theme"), selectTheme: byId("select-theme"),
  btnGhost: byId("btn-ghost"), ghostRefGroup: byId("ghost-ref-group"), ghostBaseInput: byId("ghost-base-input"),
  btnGhostRefresh: byId("btn-ghost-refresh"), ghostBanner: byId("ghost-banner"), ghostBannerText: byId("ghost-banner-text"),
  canvasStage: byId("canvas-stage"), lensStage: byId("lens-stage"), lensBtns: [...document.querySelectorAll("[data-lens]")],
  btnLangSv: byId("btn-lang-sv"), btnLangEn: byId("btn-lang-en"),
  btnZoomIn: byId("btn-zoom-in"), btnZoomOut: byId("btn-zoom-out"), btnZoom100: byId("btn-zoom-100"),
  stageBanner: byId("stage-banner"), stageBannerText: byId("stage-banner-text"), stageBannerClear: byId("stage-banner-clear"),
  sidePanel: byId("side-panel"), spotlightBackdrop: byId("spotlight-backdrop"), spotlightInput: byId("spotlight-input"),
  spotlightMeta: byId("spotlight-meta"), spotlightResults: byId("spotlight-results"),
  actionBackdrop: byId("action-modal-backdrop"), actionModal: byId("action-modal"), toast: byId("toast"),
};

const appState = {
  model: null,
  lang: normalizeLang(safeLocalGet("nordarch.lang", "sv")),
  theme: normalizeTheme(safeLocalGet("nordarch.theme", "dark")),
  zoomLevel: "city",
  activeLens: "map",
  onlyProblems: false,
  hideDetours: true,
  showDrift: false,
  showDocs: false,
  showTrend: false,
  trendState: { loading: false, error: null, report: null },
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
  blockTab: "overview",
  contractsFilter: "",
  includeNeighborContracts: false,
  contractsCache: {},
  contractsLoading: false,
  contractsError: null,
  expandedRefKey: null,
  refsCache: {},
  refsLoading: false,
  toastTimer: null,
  lastCopiedPrompt: "",
};

function ensureBlockContracts(blockId) {
  return ensureBlockContractsState(appState, blockId, syncView);
}

function selectBlockAndSync(blockId, { additive = false, forceCity = false } = {}) {
  if (!blockId) {
    appState.selectedBlockIds = [];
    appState.spotlightPrimary = null;
    appState.selectedZoneId = null;
    appState.customIntent = null;
    syncView();
    return;
  }
  if (forceCity) {
    appState.activeLens = "map";
    appState.zoomLevel = "city";
  }
  appState.showDrift = false;
  appState.showDocs = false;
  appState.showTrend = false;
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
  appState.blockTab = "overview";
  appState.contractsFilter = "";
  appState.contractsError = null;
  appState.expandedRefKey = null;
  appState.customIntent = null;
  syncView();
  if (appState.includeNeighborContracts) ensureBlockContracts(appState.selectedBlockIds[0]);
}

const mapCanvas = createMapCanvas(document.getElementById("map-canvas"), {
  onSelectBlock(blockId, additive) {
    selectBlockAndSync(blockId, { additive });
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
    prefs.persistLayout(false).catch((err) => showToast(`Layout error: ${err.message}`));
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

const prefs = createPrefsController({
  appState,
  syncView,
  showToast,
  reloadModel: (preserveCamera) => loadModel(preserveCamera),
  onLayoutPersisted: () => (liveCtrl.isEnabled() ? liveCtrl.syncFromServer() : undefined),
});

const panelHandlers = {
  onSelectBlock(blockId) {
    if (blockId) selectBlockAndSync(blockId, { forceCity: true });
  },
  onCloseDrift() {
    appState.showDrift = false;
    syncView();
  },
  onOpenDrift() {
    appState.showDocs = false;
    appState.showTrend = false;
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
  onCloseTrend() {
    appState.showTrend = false;
    syncView();
  },
  onRefreshTrend() {
    fetchTrendData();
  },
  onIntentChange(text) {
    appState.customIntent = text;
  },
  onBlockTabChange(tab) {
    appState.blockTab = tab === "contracts" ? "contracts" : "overview";
    syncView();
    if (appState.blockTab === "contracts" && appState.selectedBlockIds.length > 0) {
      ensureBlockContracts(appState.selectedBlockIds[0]);
    }
  },
  onContractsFilterChange(text) {
    appState.contractsFilter = text;
  },
  onToggleNeighborContracts(enabled) {
    appState.includeNeighborContracts = Boolean(enabled);
    syncView();
    if (appState.includeNeighborContracts && appState.selectedBlockIds.length > 0) {
      ensureBlockContracts(appState.selectedBlockIds[0]);
    }
  },
  onToggleRefs(blockId, symbolName) {
    return toggleSymbolRefsState(appState, blockId, symbolName, syncView, showToast);
  },
  onCopyLoc(path, line) {
    copyLocation(path, line, appState.lang, showToast);
  },
  onOpenLoc(path, line) {
    openInEditor(path, line, appState.lang, showToast);
  },
  onIgnoreCycle(cycle) {
    return actions.ignoreCycle(cycle);
  },
  onRestoreCycle(cycle) {
    return actions.restoreCycle(cycle);
  },
  async onCopyMission(promptText) {
    appState.lastCopiedPrompt = promptText;
    window.__NORDARCH_LAST_PROMPT__ = promptText;
    const ok = await copyTextToClipboard(promptText);
    showToast(t(appState.lang, ok ? "mission.copied" : "mission.blocked"));
  },
};

let projectSwitcher = null;

function syncView() {
  applyTheme(appState.theme);
  applyStaticTranslations(appState.lang);
  updateTopbarView(els, appState);
  projectSwitcher?.refreshLabels();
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

async function fetchGhostDiff() {
  await loadGhostDiffIntoState(appState, els.ghostBaseInput);
  syncView();
}

async function fetchTrendData() {
  appState.trendState = { loading: true, error: null, report: appState.trendState?.report || null };
  syncView();
  try {
    const res = await fetch("/api/trend?limit=8", { cache: "no-store" });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    appState.trendState = { loading: false, error: null, report: data };
  } catch (err) {
    appState.trendState = { loading: false, error: err.message, report: null };
  }
  syncView();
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
    await loadModel(true, appState.activeLens === "map");
    await liveCtrl.syncFromServer();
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
    selectBlockAndSync(item.id, { forceCity: true });
  },
});

async function loadModel(preserveCamera = false, fitAfter = false) {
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
  appState.contractsCache = {};
  appState.contractsError = null;
  appState.refsCache = {};
  if (!preserveCamera) {
    if (model.lang) {
      appState.lang = normalizeLang(model.lang);
      safeLocalSet("nordarch.lang", appState.lang);
    }
    if (model.theme) {
      appState.theme = normalizeTheme(model.theme);
      safeLocalSet("nordarch.theme", appState.theme);
    }
    appState.zoomLevel = model.default_zoom === "system" ? "system" : "city";
    if (model.git_base_ref) {
      appState.showGhost = true;
      appState.ghostBaseRef = model.git_base_ref;
      if (els.ghostBaseInput) els.ghostBaseInput.value = model.git_base_ref;
      fetchGhostDiff();
    }
  }
  mapCanvas.setModel(model, preserveCamera && !fitAfter);
  if (appState.showGhost && preserveCamera) {
    fetchGhostDiff();
  }
  syncView();
  if (preserveCamera) {
    refreshOpenContractViews(appState, syncView, showToast);
  }
}

const liveCtrl = createLiveController({
  intervalMs: 2500,
  shouldDefer: () =>
    actions.isOpen() ||
    spotlight.isOpen() ||
    Boolean(document.activeElement?.closest("#side-panel input, #side-panel textarea")),
  async onChange() {
    await loadModel(true);
    showToast(t(appState.lang, "live.updated"));
  },
  onStatusChange(active) {
    els.btnLive?.classList.toggle("active", active);
    els.btnLive?.setAttribute("aria-pressed", String(active));
  },
});
if (window.__NORDARCH_DEBUG__) window.__NORDARCH_DEBUG__.live = liveCtrl;
els.btnLive?.addEventListener("click", () => {
  const active = liveCtrl.toggle();
  showToast(t(appState.lang, active ? "live.resumed" : "live.paused"));
});
document.addEventListener("focusout", () => setTimeout(() => liveCtrl.flushPending(), 50));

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
  if (appState.showDrift) { appState.showDocs = false; appState.showTrend = false; }
  syncView();
});
els.btnDocs.addEventListener("click", () => {
  appState.showDocs = !appState.showDocs;
  if (appState.showDocs) { appState.showDrift = false; appState.showTrend = false; }
  syncView();
});
els.btnTrend?.addEventListener("click", () => {
  appState.showTrend = !appState.showTrend;
  if (appState.showTrend) {
    appState.showDrift = false;
    appState.showDocs = false;
    fetchTrendData();
  } else {
    syncView();
  }
});
els.btnExportPng?.addEventListener("click", () => {
  const ok = exportCanvasPng(document.getElementById("map-canvas"), appState.model?.project || "nordarch");
  showToast(t(appState.lang, ok ? "export.png_ok" : "export.err"));
});
els.btnExportSvg?.addEventListener("click", async () => {
  const res = await exportModelSvg(appState.theme, appState.hideDetours, appState.model?.project || "nordarch");
  showToast(t(appState.lang, res.ok ? "export.svg_ok" : "export.err"));
});
els.btnTheme.addEventListener("click", prefs.toggleTheme);
els.selectTheme?.addEventListener("change", (ev) => prefs.setTheme(ev.target.value));
projectSwitcher = createProjectSwitcher({
  selectProject: els.selectProject,
  btnOpenProject: els.btnOpenProject,
  btnActivateProject: els.btnActivateProject,
  actionBackdrop: els.actionBackdrop,
  actionModal: els.actionModal,
  appState,
  showToast,
  loadModel,
  liveCtrl,
});
els.btnLegendHelp?.addEventListener("click", () => {
  openLegendModal({
    actionBackdrop: els.actionBackdrop,
    actionModal: els.actionModal,
    appState,
    onJumpBlock: (id) => selectBlockAndSync(id, { forceCity: true }),
  });
});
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
els.btnLangSv.addEventListener("click", () => prefs.setLanguage("sv"));
els.btnLangEn.addEventListener("click", () => prefs.setLanguage("en"));
els.btnSearch.addEventListener("click", spotlight.open);
els.btnFit.addEventListener("click", () => mapCanvas.fitAll());
els.btnResetLayout.addEventListener("click", prefs.resetLayout);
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

loadModel(false)
  .then(() => {
    projectSwitcher.loadProjectsList(true);
    liveCtrl.start();
  })
  .catch((err) => {
    console.error("Kunde inte ladda NordArch UI:", err);
    els.sidePanel.textContent = `Load error: ${err.message}`;
  });
