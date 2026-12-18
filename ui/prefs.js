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
    actionModal.querySelector("#f-project-root")?.focus();
    actionModal.querySelector("#btn-project-modal-close")?.addEventListener("click", closeModal);
    actionModal.querySelector("#btn-project-modal-cancel")?.addEventListener("click", closeModal);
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
