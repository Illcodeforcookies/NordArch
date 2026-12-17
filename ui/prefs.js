import { normalizeLang, normalizeTheme, t } from "./i18n.js";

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

export function createProjectSwitcher({ selectProject, projectName, appState, showToast, loadModel, liveCtrl }) {
  async function loadProjectsList() {
    if (!selectProject) return;
    try {
      const res = await fetch("/api/projects", { cache: "no-store" });
      if (!res.ok) return;
      const data = await res.json();
      const list = data.projects || [];
      selectProject.innerHTML = "";
      for (const p of list) {
        const opt = document.createElement("option");
        opt.value = p.root;
        opt.textContent = p.name;
        if (p.root === data.current_root) opt.selected = true;
        selectProject.appendChild(opt);
      }
      selectProject.classList.toggle("hidden", list.length <= 1);
      projectName?.classList.toggle("hidden", list.length > 1);
    } catch (err) {
      console.warn("loadProjectsList failed:", err);
    }
  }

  async function switchProject(nextRoot) {
    if (!nextRoot) return;
    try {
      const res = await fetch("/api/projects/switch", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ root: nextRoot }),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        showToast(t(appState.lang, "project.switch_err", { msg: data.error || res.status }));
        await loadProjectsList();
        return;
      }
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
    } catch (err) {
      showToast(t(appState.lang, "project.switch_err", { msg: err.message }));
    }
  }

  selectProject?.addEventListener("change", (ev) => switchProject(ev.target.value));
  return { loadProjectsList, switchProject };
}
