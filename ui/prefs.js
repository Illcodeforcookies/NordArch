import { esc, normalizeLang, normalizeTheme, t } from "./i18n.js";

const THEME_TOAST_KEYS = {
  dark: "theme.dark_toast",
  nordic_pine: "theme.nordic_pine_toast",
  nordic_slate: "theme.nordic_slate_toast",
  nordic_blueprint: "theme.nordic_blueprint_toast",
  default: "theme.default_toast",
  high_contrast: "theme.high_contrast_toast",
  colorblind: "theme.on",
};

export function safeLocalGet(key, fallback) {
  try {
    return window.localStorage?.getItem(key) || fallback;
  } catch (err) {
    console.warn("localStorage read failed:", err);
    return fallback;
  }
}

export function safeLocalSet(key, val) {
  try {
    window.localStorage?.setItem(key, val);
  } catch (err) {
    console.warn("localStorage write failed:", err);
  }
}

async function persistUserPrefs(patch) {
  try {
    await fetch("/api/prefs", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch),
    });
  } catch (err) {
    console.warn("persist prefs failed:", err);
  }
}

export function createPrefsController({ appState, syncView, showToast, reloadModel, onLayoutPersisted }) {
  let lastNonColorblindTheme = normalizeTheme(
    safeLocalGet(
      "nordarch.prevTheme",
      appState.theme && appState.theme !== "colorblind" ? appState.theme : "dark"
    )
  );
  if (lastNonColorblindTheme === "colorblind") {
    lastNonColorblindTheme = "dark";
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
    if (onLayoutPersisted) await onLayoutPersisted();
    if (!silentReadOnly) {
      showToast(t(appState.lang, data.saved ? "layout.saved" : "layout.updated"));
    }
  }

  function setTheme(nextTheme) {
    const norm = normalizeTheme(nextTheme);
    if (norm !== "colorblind") {
      lastNonColorblindTheme = norm;
      safeLocalSet("nordarch.prevTheme", norm);
    }
    appState.theme = norm;
    safeLocalSet("nordarch.theme", norm);
    syncView();
    const msgKey = THEME_TOAST_KEYS[norm] || "theme.dark_toast";
    showToast(t(appState.lang, msgKey));
    persistUserPrefs({ theme: norm });
    persistLayout(true).catch((err) => console.warn("persist theme failed:", err));
  }

  function toggleTheme() {
    setTheme(appState.theme === "colorblind" ? lastNonColorblindTheme || "dark" : "colorblind");
  }

  function setLanguage(nextLang) {
    const norm = normalizeLang(nextLang);
    if (appState.lang === norm) return;
    appState.lang = norm;
    safeLocalSet("nordarch.lang", norm);
    syncView();
    showToast(t(norm, "lang.saved"));
    persistUserPrefs({ lang: norm });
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
      if (onLayoutPersisted) await onLayoutPersisted();
    }
    appState.selectedBlockIds = [];
    appState.selectedZoneId = null;
    appState.spotlightPrimary = null;
    appState.onlyProblems = false;
    appState.showDrift = false;
    appState.showDocs = false;
    appState.showTrend = false;
    await reloadModel(false);
    showToast(t(appState.lang, "layout.reset_ok"));
  }

  return { persistLayout, setTheme, toggleTheme, setLanguage, resetLayout };
}

export function createProjectSwitcher({ selectProject, btnOpenProject, actionBackdrop, actionModal, appState, showToast, loadModel, liveCtrl }) {
  const OPEN_OPT_VAL = "__open_project__";
  let lastProjectsData = { current_root: "", projects: [] };

  function renderSelectOptions(data) {
    if (!selectProject) return;
    const list = data.projects || [];
    selectProject.innerHTML = "";
    for (const p of list) {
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
    if (!selectProject) return;
    const opt = selectProject.querySelector(`option[value="${OPEN_OPT_VAL}"]`);
    if (opt) opt.textContent = t(appState.lang, "project.open_option");
  }

  async function loadProjectsList() {
    if (!selectProject) return;
    try {
      const res = await fetch("/api/projects", { cache: "no-store" });
      if (!res.ok) return;
      const data = await res.json();
      lastProjectsData = {
        current_root: data.current_root || "",
        projects: data.projects || [],
      };
      renderSelectOptions(lastProjectsData);
    } catch (err) {
      console.warn("loadProjectsList failed:", err);
    }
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
        await loadProjectsList();
        return false;
      }
      if (fromModal) closeModal();
      appState.selectedBlockIds = [];
      appState.selectedZoneId = null;
      appState.spotlightPrimary = null;
      appState.showDrift = false;
      appState.showDocs = false;
      appState.showTrend = false;
      appState.trendState = { loading: false, error: null, report: null };
      appState.showGhost = false;
      appState.ghostDiff = null;
      appState.ghostError = null;
      await loadModel(false);
      await loadProjectsList();
      await liveCtrl.syncFromServer();
      showToast(t(appState.lang, "project.switched", { name: data.project || "" }));
      return true;
    } catch (err) {
      const msg = t(appState.lang, "project.switch_err", { msg: err.message });
      if (fromModal) showModalError(err.message);
      showToast(msg);
      return false;
    }
  }

  async function openProjectModal() {
    if (!actionBackdrop || !actionModal) return;
    await loadProjectsList();
    const lang = appState.lang;
    const list = lastProjectsData.projects || [];
    const current = lastProjectsData.current_root || "";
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
    actionModal.innerHTML = `
      <form id="project-switch-form" class="action-form">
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
      </form>
    `;
    actionBackdrop.classList.remove("hidden");
    const drivesEl = actionModal.querySelector("#project-browse-drives");
    const btnUpEl = actionModal.querySelector("#btn-browse-up");
    const pathEl = actionModal.querySelector("#project-browse-path");
    const btnOpenHereEl = actionModal.querySelector("#btn-browse-open-current");
    const listEl = actionModal.querySelector("#project-browse-list");
    const noteEl = actionModal.querySelector("#project-browse-note");
    let browseReqSeq = 0;
    let browseParentPath = "";
    let browseCurrentPath = "";

    async function browseDir(targetPath = "") {
      const seq = ++browseReqSeq;
      if (listEl) listEl.innerHTML = `<div class="browse-empty">${esc(t(lang, "project.browse_loading"))}</div>`;
      if (noteEl) noteEl.classList.add("hidden");
      try {
        const url = targetPath
          ? `/api/projects/browse?path=${encodeURIComponent(targetPath)}`
          : "/api/projects/browse";
        const res = await fetch(url, { cache: "no-store" });
        const data = await res.json().catch(() => ({}));
        if (seq !== browseReqSeq) return;
        if (!res.ok) {
          if (listEl) {
            listEl.innerHTML = `<div class="browse-empty">${esc(t(lang, "project.browse_err", { msg: data.error || res.status }))}</div>`;
          }
          return;
        }
        browseCurrentPath = data.current_path || "";
        browseParentPath = data.parent_path || "";
        if (pathEl) pathEl.textContent = browseCurrentPath;
        if (btnUpEl) btnUpEl.disabled = !browseParentPath;
        if (btnOpenHereEl) {
          btnOpenHereEl.classList.toggle("hidden", !data.current_has_arch);
        }
        if (drivesEl) {
          const curUpper = browseCurrentPath.toUpperCase();
          drivesEl.innerHTML = (data.drives || [])
            .map((d) => {
              const active = curUpper.startsWith(d.toUpperCase());
              return `<button type="button" class="ghost-btn browse-drive-btn${active ? " active" : ""}" data-browse-drive="${esc(d)}">${esc(d)}</button>`;
            })
            .join("");
        }
        const entries = data.entries || [];
        if (listEl) {
          listEl.innerHTML = entries.length
            ? entries
                .map((entry) => {
                  if (entry.has_arch) {
                    const extra =
                      entry.project_name && entry.project_name !== entry.name
                        ? ` · ${entry.project_name}`
                        : "";
                    return `<div class="browse-row">
                      <button type="button" class="browse-row-main is-project" data-browse-open="${esc(entry.path)}">
                        <span class="browse-row-name">📁 ${esc(entry.name)}${esc(extra)}</span>
                        <span class="browse-row-badges">
                          <span class="badge badge-health green">${esc(t(lang, "project.browse_has_arch"))}</span>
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
                .join("")
            : `<div class="browse-empty">${esc(t(lang, "project.browse_empty"))}</div>`;
        }
        if (noteEl) {
          noteEl.textContent = data.truncated ? t(lang, "project.browse_truncated", { n: entries.length }) : "";
          noteEl.classList.toggle("hidden", !data.truncated);
        }
      } catch (err) {
        if (seq !== browseReqSeq) return;
        if (listEl) {
          listEl.innerHTML = `<div class="browse-empty">${esc(t(lang, "project.browse_err", { msg: err.message }))}</div>`;
        }
      }
    }

    actionModal.querySelector("#btn-project-modal-close")?.addEventListener("click", closeModal);
    actionModal.querySelector("#btn-project-modal-cancel")?.addEventListener("click", closeModal);
    btnUpEl?.addEventListener("click", () => {
      if (browseParentPath) browseDir(browseParentPath);
    });
    btnOpenHereEl?.addEventListener("click", () => {
      if (browseCurrentPath) switchProject(browseCurrentPath, true);
    });
    drivesEl?.addEventListener("click", (ev) => {
      const btn = ev.target.closest("[data-browse-drive]");
      if (btn) browseDir(btn.getAttribute("data-browse-drive") || "");
    });
    listEl?.addEventListener("click", (ev) => {
      const openBtn = ev.target.closest("[data-browse-open]");
      if (openBtn) {
        const p = openBtn.getAttribute("data-browse-open");
        if (p) switchProject(p, true);
        return;
      }
      const dirBtn = ev.target.closest("[data-browse-dir],[data-browse-into]");
      if (dirBtn) {
        const p = dirBtn.getAttribute("data-browse-dir") || dirBtn.getAttribute("data-browse-into");
        if (p) browseDir(p);
      }
    });
    actionModal.querySelectorAll(".project-item-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        const root = btn.getAttribute("data-project-root");
        if (root) switchProject(root, true);
      });
    });
    actionModal.querySelector("#project-switch-form")?.addEventListener("submit", (ev) => {
      ev.preventDefault();
      const rootVal = actionModal.querySelector("#f-project-root")?.value || "";
      switchProject(rootVal, true);
    });
    await browseDir("");
  }

  selectProject?.addEventListener("change", (ev) => {
    const val = ev.target.value;
    if (val === OPEN_OPT_VAL) {
      if (lastProjectsData.current_root) {
        selectProject.value = lastProjectsData.current_root;
      }
      openProjectModal();
      return;
    }
    switchProject(val, false);
  });
  btnOpenProject?.addEventListener("click", openProjectModal);
  actionBackdrop?.addEventListener("click", (ev) => {
    if (ev.target === actionBackdrop && actionModal?.querySelector("#project-switch-form")) {
      closeModal();
    }
  });

  return { loadProjectsList, refreshLabels, switchProject, openProjectModal };
}
