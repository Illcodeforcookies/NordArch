import { closeOverlayPanels } from "./app_events.js";
import { esc, t } from "./i18n.js";

export function createProjectSwitcher({
  selectProject,
  btnOpenProject,
  btnActivateProject,
  actionBackdrop,
  actionModal,
  appState,
  showToast,
  loadModel,
  liveCtrl,
}) {
  const OPEN_OPT_VAL = "__open_project__";
  let lastProjectsData = {
    current_root: "",
    projects: [],
    can_activate: false,
    desktop_app: false,
    available_browsers: [],
    prefs: {},
  };
  let initialModalHandled = false;
  let byeHookAttached = false;

  function folderBaseName(dirPath) {
    const clean = (dirPath || "").replace(/[\\/]+$/, "");
    const parts = clean.split(/[\\/]/).filter(Boolean);
    return parts[parts.length - 1] || clean || "Projekt";
  }

  function browserLabel(lang, id) {
    const key = `project.browser_opt.${id}`;
    const text = t(lang, key);
    return text === key ? id : text;
  }

  function attachDesktopExitHook() {
    if (byeHookAttached || !lastProjectsData.desktop_app) return;
    byeHookAttached = true;
    window.addEventListener("pagehide", () => {
      try {
        navigator.sendBeacon?.("/api/bye", "");
      } catch (err) {
        console.warn("sendBeacon /api/bye failed:", err);
      }
    });
  }

  function renderSelectOptions(data) {
    if (!selectProject) return;
    selectProject.innerHTML = "";
    for (const p of data.projects || []) {
      const opt = document.createElement("option");
      opt.value = p.root;
      opt.textContent = p.name;
      if (p.root === data.current_root) opt.selected = true;
      selectProject.appendChild(opt);
    }
    const openOpt = document.createElement("option");
    openOpt.value = OPEN_OPT_VAL;
    openOpt.textContent = t(appState.lang, "project.open_option");
    selectProject.appendChild(openOpt);
    selectProject.classList.remove("hidden");
  }

  function refreshLabels() {
    const opt = selectProject?.querySelector(`option[value="${OPEN_OPT_VAL}"]`);
    if (opt) opt.textContent = t(appState.lang, "project.open_option");
  }

  function closeModal() {
    if (!actionBackdrop || !actionModal) return;
    actionBackdrop.classList.add("hidden");
    actionModal.classList.remove("project-modal-wide");
    actionModal.innerHTML = "";
  }

  function showModalError(msg) {
    const errEl = actionModal?.querySelector("#project-form-error");
    if (!errEl) return;
    errEl.textContent = msg;
    errEl.classList.toggle("hidden", !msg);
  }

  async function saveBrowserPref(browserId) {
    const res = await fetch("/api/prefs", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ browser: browserId }),
    });
    if (!res.ok) return false;
    lastProjectsData.prefs = { ...(lastProjectsData.prefs || {}), browser: browserId };
    showToast(t(appState.lang, "project.browser_saved", { name: browserLabel(appState.lang, browserId) }));
    return true;
  }

  async function switchProject(nextRoot, fromModal = false) {
    const target = (nextRoot || "").trim();
    if (!target) return false;
    try {
      const res = await fetch("/api/projects/switch", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ root: target }),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        const msg = t(appState.lang, "project.switch_err", { msg: data.error || res.status });
        if (fromModal) showModalError(data.error || msg);
        showToast(msg);
        await loadProjectsList(false);
        return false;
      }
      if (fromModal) closeModal();
      closeOverlayPanels(appState);
      Object.assign(appState, {
        selectedBlockIds: [],
        selectedZoneId: null,
        spotlightPrimary: null,
        trendState: { loading: false, error: null, report: null },
        heatState: { loading: false, error: null, available: true, reasonCode: null, reason: null, report: null },
        showGhost: false,
        ghostDiff: null,
        ghostError: null,
      });
      await loadModel(false);
      await loadProjectsList(false);
      await liveCtrl.syncFromServer();
      const toastKey = data.preview ? "project.switched_preview" : "project.switched";
      showToast(t(appState.lang, toastKey, { name: data.project || "" }));
      return true;
    } catch (err) {
      const msg = t(appState.lang, "project.switch_err", { msg: err.message });
      if (fromModal) showModalError(err.message);
      showToast(msg);
      return false;
    }
  }

  function renderBrowseEntries(entries, lang) {
    if (!entries.length) return `<div class="browse-empty">${esc(t(lang, "project.browse_empty"))}</div>`;
    return entries
      .map((entry) => {
        if (entry.has_arch || entry.is_code_project) {
          const isArch = Boolean(entry.has_arch);
          const extra = isArch && entry.project_name && entry.project_name !== entry.name ? ` · ${entry.project_name}` : "";
          const kindCls = isArch ? "is-project" : "is-preview";
          const badgeCls = isArch ? "badge badge-health green" : "badge";
          const badgeText = t(lang, isArch ? "project.browse_has_arch" : "project.browse_preview_badge");
          return `<div class="browse-row">
            <button type="button" class="browse-row-main ${kindCls}" data-browse-open="${esc(entry.path)}">
              <span class="browse-row-name">📁 ${esc(entry.name)}${esc(extra)}</span>
              <span class="browse-row-badges">
                <span class="${badgeCls}">${esc(badgeText)}</span>
                <span class="badge">${esc(t(lang, "project.browse_open_badge"))}</span>
              </span>
            </button>
            <button type="button" class="ghost-btn browse-into-btn" data-browse-into="${esc(entry.path)}" title="${esc(t(lang, "project.browse_into_title"))}">›</button>
          </div>`;
        }
        return `<div class="browse-row">
          <button type="button" class="browse-row-main" data-browse-dir="${esc(entry.path)}">
            <span class="browse-row-name">📁 ${esc(entry.name)}</span>
            <span class="browse-row-arrow">›</span>
          </button>
        </div>`;
      })
      .join("");
  }

  function openBrowserWelcomeModal(openPickerAfter = false) {
    if (!actionBackdrop || !actionModal) return;
    const lang = appState.lang;
    const available = (lastProjectsData.available_browsers || []).filter((b) => b.available);
    const ids = available.length ? available.map((b) => b.id) : ["system"];
    const cardsHtml = ids
      .map((id) => `<button type="button" class="project-item-btn browser-choice-btn" data-browser-choice="${esc(id)}">
        <span class="project-item-main"><strong>${esc(browserLabel(lang, id))}</strong></span>
        <span class="panel-summary">${esc(t(lang, `project.browser_welcome_desc.${id}`))}</span>
      </button>`)
      .join("");

    actionModal.classList.remove("project-modal-wide");
    actionModal.innerHTML = `<div id="browser-welcome-modal" class="action-form">
      <div class="action-head">
        <h3>${esc(t(lang, "project.browser_welcome_title"))}</h3>
        <button id="btn-browser-welcome-close" type="button" class="ghost-btn">✕</button>
      </div>
      <p class="panel-summary">${esc(t(lang, "project.browser_welcome_desc"))}</p>
      <div class="browser-choice-list">${cardsHtml}</div>
      <div class="action-foot">
        <button id="btn-browser-welcome-skip" type="button" class="ghost-btn">${esc(t(lang, "project.browser_welcome_skip"))}</button>
      </div>
    </div>`;
    actionBackdrop.classList.remove("hidden");
    const finish = () => {
      closeModal();
      if (openPickerAfter) openProjectModal();
    };
    actionModal.querySelector("#btn-browser-welcome-close")?.addEventListener("click", finish);
    actionModal.querySelector("#btn-browser-welcome-skip")?.addEventListener("click", finish);
    actionModal.querySelectorAll("[data-browser-choice]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const choice = btn.getAttribute("data-browser-choice");
        if (choice) await saveBrowserPref(choice);
        finish();
      });
    });
  }

  function resetModelCaches() {
    appState.contractsCache = {};
    appState.refsCache = {};
    appState.trendState = { loading: false, error: null, report: null };
  }

  async function openActivateModal() {
    if (!actionBackdrop || !actionModal) return;
    const lang = appState.lang;
    actionModal.classList.add("project-modal-wide");
    actionModal.innerHTML = `<div id="project-activate-modal" class="action-form">
      <div class="action-head">
        <h3>${esc(t(lang, "project.activate_modal_title"))}</h3>
        <button id="btn-activate-close" type="button" class="ghost-btn">✕</button>
      </div>
      <p id="project-activate-desc" class="panel-summary">${esc(t(lang, "project.activate_loading"))}</p>
      <div id="project-activate-actions" class="setup-plan-list"></div>
      <div id="project-form-error" class="finding-card red hidden"></div>
      <div class="action-foot">
        <button id="btn-activate-cancel" type="button" class="ghost-btn">${esc(t(lang, "modal.cancel"))}</button>
        <button id="btn-activate-confirm" type="button" class="primary-btn" disabled>${esc(t(lang, "project.activate_confirm"))}</button>
      </div>
    </div>`;
    actionBackdrop.classList.remove("hidden");
    actionModal.querySelector("#btn-activate-close")?.addEventListener("click", closeModal);
    actionModal.querySelector("#btn-activate-cancel")?.addEventListener("click", closeModal);

    const descEl = actionModal.querySelector("#project-activate-desc");
    const listEl = actionModal.querySelector("#project-activate-actions");
    const confirmBtn = actionModal.querySelector("#btn-activate-confirm");
    try {
      const res = await fetch(`/api/projects/setup?lang=${encodeURIComponent(lang)}`, { cache: "no-store" });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        showModalError(data.error || t(lang, "project.activate_err", { msg: res.status }));
        return;
      }
      if (descEl) {
        descEl.textContent = t(lang, "project.activate_modal_desc", {
          zones: data.zones ?? 0,
          blocks: data.blocks ?? 0,
          docs: data.docs ?? 0,
        });
      }
      if (listEl) {
        listEl.innerHTML = (data.actions || [])
          .map((a) => {
            const st = a.status || "create";
            const badgeCls = st === "keep" ? "badge" : "badge badge-health green";
            return `<div class="setup-plan-row">
              <div class="setup-plan-meta">
                <span class="${badgeCls}">${esc(t(lang, `project.activate_status.${st}`))}</span>
                <span class="setup-plan-path">${esc(a.path)}</span>
              </div>
              <div class="setup-plan-desc">${esc(a.description || "")}</div>
            </div>`;
          })
          .join("");
      }
      if (confirmBtn) confirmBtn.disabled = false;
    } catch (err) {
      showModalError(t(lang, "project.activate_err", { msg: err.message }));
      return;
    }

    confirmBtn?.addEventListener("click", async () => {
      confirmBtn.disabled = true;
      confirmBtn.textContent = t(lang, "project.activate_working");
      showModalError("");
      try {
        const res = await fetch("/api/projects/setup", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ lang }),
        });
        const data = await res.json().catch(() => ({}));
        if (!res.ok) {
          confirmBtn.disabled = false;
          confirmBtn.textContent = t(lang, "project.activate_confirm");
          showModalError(data.error || t(lang, "project.activate_err", { msg: res.status }));
          return;
        }
        closeModal();
        resetModelCaches();
        await loadModel(false);
        await loadProjectsList(false);
        await liveCtrl.syncFromServer();
        showToast(t(lang, "project.activate_done", {
          name: data.project || "",
          n: (data.written || []).length,
        }));
      } catch (err) {
        confirmBtn.disabled = false;
        confirmBtn.textContent = t(lang, "project.activate_confirm");
        showModalError(t(lang, "project.activate_err", { msg: err.message }));
      }
    });
  }

  async function openProjectModal() {
    if (!actionBackdrop || !actionModal) return;
    await loadProjectsList(false);
    const lang = appState.lang;
    const list = lastProjectsData.projects || [];
    const current = lastProjectsData.current_root || "";
    const curBrowser = lastProjectsData.prefs?.browser || "system";
    const browserOpts = ["system", "edge", "chrome", "auto"]
      .filter((id) => {
        if (id === "system" || id === "auto" || id === curBrowser) return true;
        const found = (lastProjectsData.available_browsers || []).find((b) => b.id === id);
        return !found || found.available;
      })
      .map((id) => `<option value="${esc(id)}"${id === curBrowser ? " selected" : ""}>${esc(browserLabel(lang, id))}</option>`)
      .join("");

    const itemsHtml = list
      .map((p) => {
        const isCurrent = p.root === current;
        return `<button type="button" class="project-item-btn${isCurrent ? " active" : ""}" data-project-root="${esc(p.root)}">
          <span class="project-item-main">
            <strong>${esc(p.name)}</strong>
            ${isCurrent ? `<span class="badge badge-health green">${esc(t(lang, "project.modal_active"))}</span>` : ""}
          </span>
          <span class="project-item-path">${esc(p.root)}</span>
        </button>`;
      })
      .join("");

    actionModal.classList.add("project-modal-wide");
    actionModal.innerHTML = `<form id="project-switch-form" class="action-form">
      <div class="action-head">
        <h3>${esc(t(lang, "project.modal_title"))}</h3>
        <button id="btn-project-modal-close" type="button" class="ghost-btn">✕</button>
      </div>
      <div class="form-field">
        <span>${esc(t(lang, "project.modal_known", { n: list.length }))}</span>
        <div class="project-list-modal">${itemsHtml}</div>
      </div>
      <div id="project-browser" class="project-browser">
        <div class="browse-head">
          <span>${esc(t(lang, "project.browse_label"))}</span>
          <div id="project-browse-drives" class="browse-drives"></div>
        </div>
        <div class="browse-toolbar">
          <button id="btn-browse-up" type="button" class="ghost-btn browse-up-btn" title="${esc(t(lang, "project.browse_up_title"))}">${esc(t(lang, "project.browse_up"))}</button>
          <span id="project-browse-path" class="browse-path-text">${esc(t(lang, "project.browse_loading"))}</span>
          <button id="btn-browse-open-current" type="button" class="primary-btn browse-open-here-btn hidden">${esc(t(lang, "project.browse_open_here"))}</button>
        </div>
        <div id="project-browse-list" class="browse-list"></div>
        <div id="project-browse-note" class="browse-note hidden"></div>
      </div>
      <div class="browse-browser-row">
        <label for="select-browser-pref">${esc(t(lang, "project.browser_pref_label"))}</label>
        <select id="select-browser-pref">${browserOpts}</select>
      </div>
      <label class="form-field">
        <span>${esc(t(lang, "project.modal_path_label"))}</span>
        <input id="f-project-root" type="text" value="" placeholder="${esc(t(lang, "project.modal_path_ph"))}" />
      </label>
      <p class="panel-summary">${esc(t(lang, "project.modal_hint"))}</p>
      <div id="project-form-error" class="finding-card red hidden"></div>
      <div class="action-foot">
        <button id="btn-project-modal-cancel" type="button" class="ghost-btn">${esc(t(lang, "modal.cancel"))}</button>
        <button id="btn-project-submit" type="submit" class="primary-btn">${esc(t(lang, "project.modal_submit"))}</button>
      </div>
    </form>`;
    actionBackdrop.classList.remove("hidden");

    const drivesEl = actionModal.querySelector("#project-browse-drives");
    const btnUpEl = actionModal.querySelector("#btn-browse-up");
    const pathEl = actionModal.querySelector("#project-browse-path");
    const btnOpenHereEl = actionModal.querySelector("#btn-browse-open-current");
    const listEl = actionModal.querySelector("#project-browse-list");
    const noteEl = actionModal.querySelector("#project-browse-note");
    const rootInput = actionModal.querySelector("#f-project-root");
    const submitBtn = actionModal.querySelector("#btn-project-submit");
    const browseState = { seq: 0, parentPath: "", currentPath: "", hasArch: false, isCode: false, projectName: null };

    function syncSubmitLabel() {
      if (!submitBtn) return;
      if ((rootInput?.value || "").trim()) {
        submitBtn.textContent = t(lang, "project.modal_submit");
        return;
      }
      const name = browseState.projectName || folderBaseName(browseState.currentPath);
      if (browseState.hasArch) submitBtn.textContent = t(lang, "project.modal_submit_open", { name });
      else if (browseState.isCode) submitBtn.textContent = t(lang, "project.modal_submit_preview", { name });
      else submitBtn.textContent = t(lang, "project.modal_submit_dir");
    }

    async function browseDir(targetPath = "") {
      const seq = ++browseState.seq;
      if (listEl) listEl.innerHTML = `<div class="browse-empty">${esc(t(lang, "project.browse_loading"))}</div>`;
      if (noteEl) noteEl.classList.add("hidden");
      showModalError("");
      try {
        const url = targetPath ? `/api/projects/browse?path=${encodeURIComponent(targetPath)}` : "/api/projects/browse";
        const res = await fetch(url, { cache: "no-store" });
        const data = await res.json().catch(() => ({}));
        if (seq !== browseState.seq) return;
        if (!res.ok) {
          if (listEl) listEl.innerHTML = `<div class="browse-empty">${esc(t(lang, "project.browse_err", { msg: data.error || res.status }))}</div>`;
          return;
        }
        browseState.currentPath = data.current_path || "";
        browseState.parentPath = data.parent_path || "";
        browseState.hasArch = Boolean(data.current_has_arch);
        browseState.isCode = Boolean(data.current_is_code_project);
        browseState.projectName = data.current_project_name || null;
        if (pathEl) pathEl.textContent = browseState.currentPath;
        if (btnUpEl) btnUpEl.disabled = !browseState.parentPath;
        if (btnOpenHereEl) btnOpenHereEl.classList.toggle("hidden", !(browseState.hasArch || browseState.isCode));
        if (drivesEl) {
          const curUpper = browseState.currentPath.toUpperCase();
          drivesEl.innerHTML = (data.drives || [])
            .map((d) => `<button type="button" class="ghost-btn browse-drive-btn${curUpper.startsWith(d.toUpperCase()) ? " active" : ""}" data-browse-drive="${esc(d)}">${esc(d)}</button>`)
            .join("");
        }
        const entries = data.entries || [];
        if (listEl) listEl.innerHTML = renderBrowseEntries(entries, lang);
        if (noteEl) {
          noteEl.textContent = data.truncated ? t(lang, "project.browse_truncated", { n: entries.length }) : "";
          noteEl.classList.toggle("hidden", !data.truncated);
        }
        syncSubmitLabel();
      } catch (err) {
        if (seq === browseState.seq && listEl) {
          listEl.innerHTML = `<div class="browse-empty">${esc(t(lang, "project.browse_err", { msg: err.message }))}</div>`;
        }
      }
    }

    actionModal.querySelector("#btn-project-modal-close")?.addEventListener("click", closeModal);
    actionModal.querySelector("#btn-project-modal-cancel")?.addEventListener("click", closeModal);
    btnUpEl?.addEventListener("click", () => { if (browseState.parentPath) browseDir(browseState.parentPath); });
    btnOpenHereEl?.addEventListener("click", () => { if (browseState.currentPath) switchProject(browseState.currentPath, true); });
    rootInput?.addEventListener("input", syncSubmitLabel);
    actionModal.querySelector("#select-browser-pref")?.addEventListener("change", (ev) => saveBrowserPref(ev.target.value));
    drivesEl?.addEventListener("click", (ev) => {
      const btn = ev.target.closest("[data-browse-drive]");
      if (btn) browseDir(btn.getAttribute("data-browse-drive") || "");
    });
    listEl?.addEventListener("click", (ev) => {
      const openBtn = ev.target.closest("[data-browse-open]");
      if (openBtn) { switchProject(openBtn.getAttribute("data-browse-open") || "", true); return; }
      const dirBtn = ev.target.closest("[data-browse-dir],[data-browse-into]");
      if (dirBtn) browseDir(dirBtn.getAttribute("data-browse-dir") || dirBtn.getAttribute("data-browse-into") || "");
    });
    actionModal.querySelectorAll(".project-item-btn").forEach((btn) => {
      btn.addEventListener("click", () => switchProject(btn.getAttribute("data-project-root") || "", true));
    });
    actionModal.querySelector("#project-switch-form")?.addEventListener("submit", (ev) => {
      ev.preventDefault();
      const target = (rootInput?.value || "").trim() || browseState.currentPath;
      switchProject(target, true);
    });
    await browseDir("");
  }

  async function loadProjectsList(triggerInitialModals = false) {
    if (!selectProject) return;
    try {
      const res = await fetch("/api/projects", { cache: "no-store" });
      if (!res.ok) return;
      const data = await res.json();
      lastProjectsData = {
        current_root: data.current_root || "",
        projects: data.projects || [],
        preview: Boolean(data.preview),
        can_activate: Boolean(data.can_activate),
        desktop_app: Boolean(data.desktop_app),
        open_picker_on_load: Boolean(data.open_picker_on_load),
        needs_browser_choice: Boolean(data.needs_browser_choice),
        available_browsers: data.available_browsers || [],
        prefs: data.prefs || {},
      };
      renderSelectOptions(lastProjectsData);
      btnActivateProject?.classList.toggle("hidden", !lastProjectsData.can_activate);
      attachDesktopExitHook();
      if (triggerInitialModals && !initialModalHandled) {
        initialModalHandled = true;
        if (lastProjectsData.needs_browser_choice) openBrowserWelcomeModal(lastProjectsData.open_picker_on_load);
        else if (lastProjectsData.open_picker_on_load) openProjectModal();
      }
    } catch (err) {
      console.warn("loadProjectsList failed:", err);
    }
  }

  selectProject?.addEventListener("change", (ev) => {
    const val = ev.target.value;
    if (val === OPEN_OPT_VAL) {
      if (lastProjectsData.current_root) selectProject.value = lastProjectsData.current_root;
      openProjectModal();
      return;
    }
    switchProject(val, false);
  });
  btnOpenProject?.addEventListener("click", openProjectModal);
  btnActivateProject?.addEventListener("click", openActivateModal);
  actionBackdrop?.addEventListener("click", (ev) => {
    if (
      ev.target === actionBackdrop &&
      actionModal?.querySelector("#project-switch-form,#browser-welcome-modal,#project-activate-modal,#legend-help-modal")
    ) {
      closeModal();
    }
  });

  return { loadProjectsList, refreshLabels, switchProject, openProjectModal };
}
