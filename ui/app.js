import { createActionController } from "./actions.js";
import { bindAppEvents, closeOverlayPanels, createPanelHandlers } from "./app_events.js";
import { createMapCanvas } from "./canvas.js";
import { buildActiveWhatifOverlay } from "./canvas_whatif.js";
import { loadCleanupState } from "./cleanup.js";
import { ensureBlockContractsState, refreshOpenContractViews } from "./contracts.js";
import { loadEdgeDetailState } from "./edge_inspector.js";
import { loadHeatState } from "./heat.js";
import { loadReviewState } from "./review.js";
import { loadHotspotsState } from "./hotspots.js";
import { loadStateAudit } from "./state.js";
import { applyStaticTranslations, applyTheme, normalizeLang, normalizeTheme, t } from "./i18n.js";
import { createLensHandlers, loadGhostDiffIntoState, renderLensStage, updateTopbarView } from "./lenses.js";
import { createLiveController } from "./live.js";
import { renderSidePanel } from "./panel.js";
import { loadPortfolioState, renderPortfolioStage } from "./portfolio.js";
import { createPrefsController, safeLocalGet, safeLocalSet } from "./prefs.js";
import { createProjectSwitcher } from "./project_modal.js";
import { createSpotlight } from "./spotlight.js";
import { loadDataflowState, loadMissionState, loadPlanState } from "./v2_panels.js";

const byId = (id) => document.getElementById(id);
const els = {
  projectName: byId("project-name"), selectProject: byId("select-project"), btnOpenProject: byId("btn-open-project"), btnActivateProject: byId("btn-activate-project"), readonlyBadge: byId("readonly-badge"), healthPill: byId("health-pill"),
  btnZoomSystem: byId("btn-zoom-system"), btnZoomCity: byId("btn-zoom-city"),
  countZones: byId("count-zones"), countBlocks: byId("count-blocks"),
  btnProblems: byId("btn-problems"), countProblems: byId("count-problems"),
  btnDetours: byId("btn-detours"), countRedundant: byId("count-redundant"),
  btnDrift: byId("btn-drift"), countDrift: byId("count-drift"),
  btnDocs: byId("btn-docs"), countDocs: byId("count-docs"), btnTrend: byId("btn-trend"), btnCleanup: byId("btn-cleanup"), countCleanup: byId("count-cleanup"),
  btnHeat: byId("btn-heat"), countHeat: byId("count-heat"), heatWindowGroup: byId("heat-window-group"), btnHeat30: byId("btn-heat-30"), btnHeat90: byId("btn-heat-90"),
  btnExportPng: byId("btn-export-png"), btnExportSvg: byId("btn-export-svg"),
  btnSearch: byId("btn-search"), btnFit: byId("btn-fit"), btnLive: byId("btn-live"), btnLegendHelp: byId("btn-legend-help"), legendHeatGroup: byId("legend-heat-group"),
  btnResetLayout: byId("btn-reset-layout"), btnTheme: byId("btn-theme"), selectTheme: byId("select-theme"),
  modeBtns: [...document.querySelectorAll("[data-mode]")], badgeApprove: byId("badge-approve"), approveStatusPill: byId("approve-status-pill"),
  subbarMap: byId("subbar-map"), subbarApprove: byId("subbar-approve"), subbarNext: byId("subbar-next"),
  btnToolsMenu: byId("btn-tools-menu"), toolsPopover: byId("tools-popover"),
  selectMapFlow: byId("select-map-flow"), btnWhatif: byId("btn-whatif"), btnMission: byId("btn-mission"),
  btnPlan: byId("btn-plan"), btnDataflow: byId("btn-dataflow"),
  lensReturnBar: byId("lens-return-bar"), lensActiveBadge: byId("lens-active-badge"), btnBackToMap: byId("btn-back-to-map"),
  workspace: byId("workspace"), portfolioStage: byId("portfolio-stage"),
  btnGhost: byId("btn-ghost"), btnReview: byId("btn-review"), btnHotspots: byId("btn-hotspots"), btnState: byId("btn-state"), ghostRefGroup: byId("ghost-ref-group"), ghostBaseInput: byId("ghost-base-input"),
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
  decisionMode: "map",
  lastApproveTab: "review",
  lastNextTab: "plan",
  toolsMenuOpen: false,
  showPortfolio: false,
  portfolioState: { loading: false, error: null, fallback: false, report: null },
  activeFlowId: null,
  showMission: false,
  missionState: { loading: false, error: null, notAvailable: false, data: null },
  showWhatif: false,
  whatifState: { op: "move_block", loading: false, error: null, notAvailable: false, result: null },
  showPlan: false,
  planState: { loading: false, error: null, notAvailable: false, report: null },
  showDataflow: false,
  dataflowState: { loading: false, error: null, notAvailable: false, report: null },
  splitGroups: 2,
  splitState: { blockId: null, groups: 2, loading: false, error: null, notAvailable: false, report: null },
  onlyProblems: false,
  hideDetours: true,
  showDrift: false,
  showDocs: false,
  showTrend: false,
  trendState: { loading: false, error: null, report: null },
  showCleanup: false,
  cleanupFilter: "",
  cleanupState: { loading: false, error: null, report: null },
  showHeat: false,
  heatDays: 30,
  heatState: { loading: false, error: null, available: true, reasonCode: null, reason: null, report: null },
  selectedHeatPair: null,
  showReview: false,
  reviewBaseRef: "",
  reviewState: { loading: false, error: null, available: true, baseRef: null, reasonCode: null, reason: null, report: null },
  showHotspots: false,
  hotspotsDays: 30,
  hotspotsShowAll: false,
  hotspotsState: { loading: false, error: null, report: null },
  showState: false,
  stateKind: "default",
  statePureOnly: false,
  stateAudit: { loading: false, error: null, report: null },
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
  selectedEdge: null,
  edgeState: { loading: false, error: null, report: null },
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
    appState.selectedEdge = null;
    appState.customIntent = null;
    syncView();
    return;
  }
  if (forceCity) {
    appState.activeLens = "map";
    appState.zoomLevel = "city";
  }
  closeOverlayPanels(appState);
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
  onSelectEdge(from, to) {
    closeOverlayPanels(appState);
    appState.selectedBlockIds = [];
    appState.selectedZoneId = null;
    appState.spotlightPrimary = null;
    appState.selectedEdge = { from, to };
    loadEdgeDetailState(appState, from, to, syncView);
  },
  onSelectHeatPair(blockA, blockB) {
    appState.selectedBlockIds = [];
    appState.selectedZoneId = null;
    appState.spotlightPrimary = null;
    appState.selectedEdge = null;
    appState.showHeat = true;
    appState.selectedHeatPair = blockA && blockB ? { block_a: blockA, block_b: blockB } : null;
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
    selectedEdge: appState.selectedEdge,
    spotlightPrimary: appState.spotlightPrimary,
    ghostDiff: appState.showGhost ? appState.ghostDiff : null,
    heatReport: appState.showHeat && appState.heatState?.available ? appState.heatState.report : null,
    selectedHeatPair: appState.showHeat ? appState.selectedHeatPair : null,
    activeFlowId: appState.activeFlowId || null,
    whatifOverlay: appState.showWhatif && appState.whatifState?.result
      ? buildActiveWhatifOverlay(appState.whatifState)
      : null,
  });
  if (appState.showPortfolio) {
    renderPortfolioStage(els.portfolioStage, appState, {
      onRefreshPortfolio: () => loadPortfolioState(appState, syncView),
      onBrowseFolder: () => projectSwitcher?.openProjectModal(),
      onClosePortfolio: () => {
        appState.showPortfolio = false;
        syncView();
      },
      onOpenProject: async (root) => {
        if (!root) return;
        const ok = await projectSwitcher?.switchProject(root, false);
        if (ok) {
          appState.showPortfolio = false;
          syncView();
        }
      },
    });
  } else if (appState.activeLens !== "map") {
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
      closeOverlayPanels(appState);
      appState.selectedBlockIds = [selectBlockId];
      appState.spotlightPrimary = selectBlockId;
      appState.customIntent = null;
    }
    await loadModel(true, appState.activeLens === "map");
    await liveCtrl.syncFromServer();
  },
});

const panelHandlers = createPanelHandlers({
  appState,
  actions,
  selectBlockAndSync,
  ensureBlockContracts,
  fetchTrendData,
  syncView,
  showToast,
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
      closeOverlayPanels(appState);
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
    appState.cleanupState = { loading: false, error: null, report: null };
    appState.cleanupFilter = "";
    appState.selectedEdge = null;
    appState.edgeState = { loading: false, error: null, report: null };
    appState.heatState = { loading: false, error: null, available: true, reasonCode: null, reason: null, report: null };
    appState.selectedHeatPair = null;
    appState.reviewState = { loading: false, error: null, available: true, baseRef: null, reasonCode: null, reason: null, report: null };
    appState.reviewBaseRef = "";
    appState.hotspotsState = { loading: false, error: null, report: null };
    appState.hotspotsShowAll = false;
    appState.stateAudit = { loading: false, error: null, report: null };
    appState.stateKind = "default";
    appState.statePureOnly = false;
    appState.activeFlowId = null;
    appState.splitState = { blockId: null, groups: 2, loading: false, error: null, notAvailable: false, report: null };
    appState.missionState = { loading: false, error: null, notAvailable: false, data: null };
    appState.planState = { loading: false, error: null, notAvailable: false, report: null };
    appState.dataflowState = { loading: false, error: null, notAvailable: false, report: null };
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
  if (appState.showGhost && preserveCamera) fetchGhostDiff();
  syncView();
  if (preserveCamera) {
    refreshOpenContractViews(appState, syncView, showToast);
    if (appState.showCleanup) loadCleanupState(appState, syncView);
    if (appState.showHeat) loadHeatState(appState, syncView);
    if (appState.showReview) loadReviewState(appState, syncView);
    if (appState.showHotspots) loadHotspotsState(appState, syncView);
    if (appState.showState) loadStateAudit(appState, syncView);
    if (appState.showMission) loadMissionState(appState, syncView);
    if (appState.showPlan) loadPlanState(appState, syncView);
    if (appState.showDataflow) loadDataflowState(appState, syncView);
    if (appState.selectedEdge) {
      loadEdgeDetailState(appState, appState.selectedEdge.from, appState.selectedEdge.to, syncView);
    }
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

projectSwitcher = createProjectSwitcher({
  selectProject: els.selectProject,
  btnOpenProject: null,
  btnActivateProject: els.btnActivateProject,
  actionBackdrop: els.actionBackdrop,
  actionModal: els.actionModal,
  appState,
  showToast,
  loadModel,
  liveCtrl,
});

function openPortfolio() {
  appState.toolsMenuOpen = false;
  appState.showPortfolio = !appState.showPortfolio;
  if (appState.showPortfolio) loadPortfolioState(appState, syncView);
  else syncView();
}

bindAppEvents({
  els,
  appState,
  mapCanvas,
  prefs,
  actions,
  spotlight,
  liveCtrl,
  selectBlockAndSync,
  fetchTrendData,
  fetchGhostDiff,
  openPortfolio,
  syncView,
  showToast,
});

loadModel(false)
  .then(() => {
    if (els.selectProject && els.selectProject.options.length === 0 && appState.model?.project) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = appState.model.project;
      els.selectProject.appendChild(opt);
    }
    projectSwitcher.loadProjectsList(true);
    liveCtrl.start();
  })
  .catch((err) => {
    console.error("Kunde inte ladda NordArch UI:", err);
    els.sidePanel.textContent = `Load error: ${err.message}`;
  });
