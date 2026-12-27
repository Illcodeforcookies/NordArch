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

export function closeOverlayPanels(appState) {
  appState.showDrift = false;
  appState.showDocs = false;
  appState.showTrend = false;
  appState.showCleanup = false;
  appState.showHeat = false;
  appState.showReview = false;
  appState.showHotspots = false;
  appState.showState = false;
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
  syncView,
  showToast,
}) {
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

  const toggleOverlay = (prop, onOpen) => {
    const next = !appState[prop];
    closeOverlayPanels(appState);
    appState[prop] = next;
    if (next && onOpen) onOpen();
    else syncView();
  };
  els.btnDrift.addEventListener("click", () => toggleOverlay("showDrift"));
  els.btnDocs.addEventListener("click", () => toggleOverlay("showDocs"));
  els.btnTrend?.addEventListener("click", () => toggleOverlay("showTrend", fetchTrendData));
  els.btnCleanup?.addEventListener("click", () =>
    toggleOverlay("showCleanup", () => loadCleanupState(appState, syncView))
  );
  els.btnHeat?.addEventListener("click", () =>
    toggleOverlay("showHeat", () => {
      const zoomChanged = appState.zoomLevel !== "city";
      appState.activeLens = "map";
      appState.zoomLevel = "city";
      if (zoomChanged) mapCanvas.fitAll();
      loadHeatState(appState, syncView);
    })
  );
  const setHeatWindow = (days) => {
    appState.heatDays = days;
    appState.selectedHeatPair = null;
    if (appState.showHeat) loadHeatState(appState, syncView);
    else syncView();
  };
  els.btnHeat30?.addEventListener("click", () => setHeatWindow(30));
  els.btnHeat90?.addEventListener("click", () => setHeatWindow(90));
  els.btnReview?.addEventListener("click", () =>
    toggleOverlay("showReview", () => loadReviewState(appState, syncView))
  );
  els.btnHotspots?.addEventListener("click", () =>
    toggleOverlay("showHotspots", () => loadHotspotsState(appState, syncView))
  );
  els.btnState?.addEventListener("click", () =>
    toggleOverlay("showState", () => loadStateAudit(appState, syncView))
  );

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
    // Om bara den passiva värmelins-bannern visas ska "Rensa" stänga värmelinsen direkt.
    if (!hadSubSelection && appState.showHeat) {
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
      else if (
        appState.spotlightPrimary ||
        appState.selectedZoneId ||
        appState.selectedEdge ||
        appState.selectedHeatPair ||
        appState.selectedBlockIds.length
      ) {
        clearSelection();
      }
    }
  });
}
