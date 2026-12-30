import { loadCleanupState } from "./cleanup.js";
import { toggleSymbolRefsState } from "./contracts.js";
import { exportCanvasPng, exportModelSvg } from "./export.js";
import { loadHeatState } from "./heat.js";
import { loadReviewState } from "./review.js";
import { loadHotspotsState } from "./hotspots.js";
import { loadStateAudit } from "./state.js";
import { t } from "./i18n.js";
import { copyLocation, openInEditor } from "./live.js";
import { openLegendModal } from "./panel_views.js";
import { copyTextToClipboard } from "./prompt.js";
import {
  clearMissionState,
  loadDataflowState,
  loadMissionState,
  loadPlanState,
  loadSplitProposal,
  runWhatifSimulation,
  saveMissionState,
} from "./v2_panels.js";

export function closeOverlayPanels(appState) {
  appState.showDrift = false;
  appState.showDocs = false;
  appState.showTrend = false;
  appState.showCleanup = false;
  appState.showHeat = false;
  appState.showReview = false;
  appState.showHotspots = false;
  appState.showState = false;
  appState.showMission = false;
  appState.showWhatif = false;
  appState.showPlan = false;
  appState.showDataflow = false;
  appState.selectedHeatPair = null;
  appState.selectedEdge = null;
}

export function createPanelHandlers({
  appState,
  actions,
  selectBlockAndSync,
  ensureBlockContracts,
  fetchTrendData,
  syncView,
  showToast,
}) {
  return {
    onSelectBlock(blockId) {
      if (blockId) selectBlockAndSync(blockId, { forceCity: true });
    },
    onCloseDrift() {
      appState.showDrift = false;
      syncView();
    },
    onOpenDrift() {
      closeOverlayPanels(appState);
      appState.decisionMode = "approve";
      appState.lastApproveTab = "drift";
      appState.showPortfolio = false;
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
      closeOverlayPanels(appState);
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
    onCloseCleanup() {
      appState.showCleanup = false;
      syncView();
    },
    onCloseHeat() {
      appState.showHeat = false;
      appState.selectedHeatPair = null;
      syncView();
    },
    onRefreshHeat() {
      loadHeatState(appState, syncView);
    },
    onSetHeatDays(days) {
      appState.heatDays = days === 90 ? 90 : 30;
      appState.selectedHeatPair = null;
      loadHeatState(appState, syncView);
    },
    onSelectHeatPair(blockA, blockB) {
      appState.selectedHeatPair = blockA && blockB ? { block_a: blockA, block_b: blockB } : null;
      syncView();
    },
    onCloseReview() {
      appState.showReview = false;
      syncView();
    },
    onRefreshReview() {
      loadReviewState(appState, syncView);
    },
    onSetReviewBase(baseRef) {
      appState.reviewBaseRef = String(baseRef || "").trim();
      loadReviewState(appState, syncView);
    },
    onCloseHotspots() {
      appState.showHotspots = false;
      syncView();
    },
    onRefreshHotspots() {
      loadHotspotsState(appState, syncView);
    },
    onSetHotspotsDays(days) {
      appState.hotspotsDays = days === 90 ? 90 : 30;
      loadHotspotsState(appState, syncView);
    },
    onToggleHotspotsAll() {
      appState.hotspotsShowAll = !appState.hotspotsShowAll;
      syncView();
    },
    onCloseState() {
      appState.showState = false;
      syncView();
    },
    onRefreshMission() {
      loadMissionState(appState, syncView);
    },
    onSaveMission(payload) {
      return saveMissionState(appState, payload, syncView, showToast);
    },
    onClearMission() {
      return clearMissionState(appState, syncView, showToast);
    },
    onCloseWhatif() {
      appState.showWhatif = false;
      syncView();
    },
    onClearFlow() {
      appState.activeFlowId = null;
      syncView();
    },
    onSetWhatifOp(op) {
      appState.whatifState = { ...(appState.whatifState || {}), op, result: null, error: null, notAvailable: false };
      syncView();
    },
    onRunWhatif(payload) {
      return runWhatifSimulation(appState, payload, syncView);
    },
    onLoadSplit(blockId, groups) {
      return loadSplitProposal(appState, blockId, groups, syncView);
    },
    onRefreshPlan() {
      loadPlanState(appState, syncView);
    },
    onRefreshDataflow() {
      loadDataflowState(appState, syncView);
    },
    onRefreshState() {
      loadStateAudit(appState, syncView);
    },
    onSetStateKind(kind) {
      appState.stateKind = kind;
      loadStateAudit(appState, syncView);
    },
    onToggleStatePureOnly(enabled) {
      appState.statePureOnly = Boolean(enabled);
      loadStateAudit(appState, syncView);
    },
    onCloseEdge() {
      appState.selectedEdge = null;
      syncView();
    },
    onRefreshCleanup() {
      loadCleanupState(appState, syncView);
    },
    onCleanupFilterChange(text) {
      appState.cleanupFilter = text;
    },
    onAllowUnused(key) {
      return actions.allowUnused(key);
    },
    onRestoreUnused(key) {
      return actions.restoreUnused(key);
    },
    onAddExcludePath(pattern) {
      return actions.addExcludePath(pattern);
    },
    onRemoveExcludePath(pattern) {
      return actions.removeExcludePath(pattern);
    },
    onIntentChange(text) {
      appState.customIntent = text;
    },
    onBlockTabChange(tab) {
      appState.blockTab = tab === "contracts" ? "contracts" : tab === "split" ? "split" : "overview";
      syncView();
      if (appState.blockTab === "contracts" && appState.selectedBlockIds.length > 0) {
        ensureBlockContracts(appState.selectedBlockIds[0]);
      } else if (appState.blockTab === "split" && appState.selectedBlockIds.length > 0) {
        loadSplitProposal(appState, appState.selectedBlockIds[0], appState.splitGroups || 2, syncView);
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
}

export function bindAppEvents({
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
}) {
  if (window.__NORDARCH_DEBUG__) window.__NORDARCH_DEBUG__.live = liveCtrl;
  els.btnLive?.addEventListener("click", () => {
    const active = liveCtrl.toggle();
    showToast(t(appState.lang, active ? "live.resumed" : "live.paused"));
  });
  document.addEventListener("focusout", () => setTimeout(() => liveCtrl.flushPending(), 50));

  const activateApproveTab = (tab) => {
    Object.assign(appState, { decisionMode: "approve", lastApproveTab: tab, showPortfolio: false, activeLens: "map", toolsMenuOpen: false, activeFlowId: null, spotlightPrimary: null, selectedBlockIds: [] });
    closeOverlayPanels(appState);
    if (tab === "review") { appState.showReview = true; loadReviewState(appState, syncView); }
    else if (tab === "ghost") { appState.showGhost = true; fetchGhostDiff(); }
    else if (tab === "drift") { appState.showDrift = true; syncView(); }
    else if (tab === "mission") { appState.showMission = true; loadMissionState(appState, syncView); }
  };

  const activateNextTab = (tab) => {
    Object.assign(appState, { decisionMode: "next", lastNextTab: tab, showPortfolio: false, activeLens: "map", toolsMenuOpen: false, activeFlowId: null, spotlightPrimary: null, selectedBlockIds: [] });
    closeOverlayPanels(appState);
    if (tab === "plan") { appState.showPlan = true; loadPlanState(appState, syncView); }
    else if (tab === "hotspots") { appState.showHotspots = true; loadHotspotsState(appState, syncView); }
    else if (tab === "heat") { appState.showHeat = true; appState.zoomLevel = "city"; loadHeatState(appState, syncView); }
    else if (tab === "cleanup") { appState.showCleanup = true; loadCleanupState(appState, syncView); }
    else if (tab === "state") { appState.showState = true; loadStateAudit(appState, syncView); }
    else if (tab === "dataflow") { appState.showDataflow = true; loadDataflowState(appState, syncView); }
    else if (tab === "trend") { appState.showTrend = true; fetchTrendData(); }
  };

  const setDecisionMode = (mode) => {
    appState.toolsMenuOpen = false;
    appState.showPortfolio = false;
    if (mode === "map") {
      appState.decisionMode = "map";
      appState.activeLens = "map";
      closeOverlayPanels(appState);
      syncView();
      mapCanvas.fitAll();
    } else if (mode === "approve") {
      activateApproveTab(appState.lastApproveTab || "review");
    } else if (mode === "next") {
      activateNextTab(appState.lastNextTab || "plan");
    }
  };

  for (const btn of els.modeBtns || []) {
    btn.addEventListener("click", () => setDecisionMode(btn.getAttribute("data-mode") || "map"));
  }
  els.btnOpenProject?.addEventListener("click", () => openPortfolio());
  els.btnToolsMenu?.addEventListener("click", (ev) => {
    ev.stopPropagation();
    appState.toolsMenuOpen = !appState.toolsMenuOpen;
    syncView();
  });
  document.addEventListener("click", (ev) => {
    if (!appState.toolsMenuOpen) return;
    if (ev.target.closest?.("#tools-popover") || ev.target.closest?.("#btn-tools-menu")) return;
    appState.toolsMenuOpen = false;
    syncView();
  });
  els.btnBackToMap?.addEventListener("click", () => setDecisionMode("map"));
  els.selectMapFlow?.addEventListener("change", (ev) => {
    appState.activeFlowId = ev.target.value || null;
    if (appState.activeFlowId) {
      appState.zoomLevel = "city";
      appState.activeLens = "map";
      appState.selectedBlockIds = [];
      appState.spotlightPrimary = null;
      appState.selectedEdge = null;
    }
    syncView();
  });
  els.btnWhatif?.addEventListener("click", () => {
    const next = !appState.showWhatif;
    closeOverlayPanels(appState);
    appState.decisionMode = "map";
    appState.activeLens = "map";
    appState.showPortfolio = false;
    appState.showWhatif = next;
    syncView();
  });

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

  const toggleOverlay = (prop, onOpen) => {
    const next = !appState[prop];
    closeOverlayPanels(appState);
    appState[prop] = next;
    if (next && onOpen) onOpen();
    else syncView();
  };
  els.btnDrift.addEventListener("click", () => activateApproveTab("drift"));
  els.btnDocs.addEventListener("click", () => {
    appState.toolsMenuOpen = false;
    appState.showPortfolio = false;
    toggleOverlay("showDocs");
  });
  els.btnTrend?.addEventListener("click", () => activateNextTab("trend"));
  els.btnCleanup?.addEventListener("click", () => activateNextTab("cleanup"));
  els.btnHeat?.addEventListener("click", () => activateNextTab("heat"));
  const setHeatWindow = (days) => {
    appState.heatDays = days;
    appState.selectedHeatPair = null;
    if (appState.showHeat) loadHeatState(appState, syncView);
    else syncView();
  };
  els.btnHeat30?.addEventListener("click", () => setHeatWindow(30));
  els.btnHeat90?.addEventListener("click", () => setHeatWindow(90));
  els.btnReview?.addEventListener("click", () => activateApproveTab("review"));
  els.btnMission?.addEventListener("click", () => activateApproveTab("mission"));
  els.btnHotspots?.addEventListener("click", () => activateNextTab("hotspots"));
  els.btnPlan?.addEventListener("click", () => activateNextTab("plan"));
  els.btnDataflow?.addEventListener("click", () => activateNextTab("dataflow"));
  els.btnState?.addEventListener("click", () => activateNextTab("state"));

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
      appState.showPortfolio = false;
      appState.toolsMenuOpen = false;
      if (appState.activeLens !== "map") appState.decisionMode = "map";
      syncView();
      if (appState.activeLens === "map") mapCanvas.fitAll();
    });
  }
  els.btnGhost?.addEventListener("click", () => {
    const next = !appState.showGhost;
    appState.decisionMode = "approve";
    appState.lastApproveTab = "ghost";
    appState.showPortfolio = false;
    closeOverlayPanels(appState);
    appState.showGhost = next;
    if (next) {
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

  const clearSelection = () => {
    const hadSubSelection = Boolean(
      appState.spotlightPrimary ||
      appState.selectedZoneId ||
      appState.selectedEdge ||
      appState.selectedHeatPair ||
      appState.selectedBlockIds.length
    );
    appState.selectedBlockIds = [];
    appState.selectedZoneId = null;
    appState.selectedEdge = null;
    appState.selectedHeatPair = null;
    appState.spotlightPrimary = null;
    // Om bara den passiva värmelins-, flödes- eller whatif-bannern visas ska "Rensa" stänga den direkt.
    if (!hadSubSelection && appState.activeFlowId) {
      appState.activeFlowId = null;
    } else if (!hadSubSelection && appState.showWhatif && appState.whatifState?.result) {
      appState.whatifState = { ...appState.whatifState, result: null };
    } else if (!hadSubSelection && appState.showHeat) {
      appState.showHeat = false;
    }
    syncView();
  };
  els.stageBannerClear.addEventListener("click", clearSelection);

  window.addEventListener("keydown", (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "k") {
      ev.preventDefault();
      spotlight.open();
    } else if (ev.key === "Escape") {
      if (actions.isOpen()) actions.close();
      else if (spotlight.isOpen()) spotlight.close();
      else if (appState.toolsMenuOpen) {
        appState.toolsMenuOpen = false;
        syncView();
      } else if (appState.showPortfolio) {
        appState.showPortfolio = false;
        syncView();
      } else if (
        appState.spotlightPrimary ||
        appState.selectedZoneId ||
        appState.selectedEdge ||
        appState.selectedHeatPair ||
        appState.selectedBlockIds.length ||
        appState.activeFlowId
      ) {
        clearSelection();
      }
    }
  });
}
