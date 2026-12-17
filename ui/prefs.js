import { normalizeLang, normalizeTheme, t } from "./i18n.js";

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

export function createPrefsController({ appState, syncView, showToast, reloadModel, onLayoutPersisted }) {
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
      if (onLayoutPersisted) await onLayoutPersisted();
    }
    appState.selectedBlockIds = [];
    appState.selectedZoneId = null;
    appState.spotlightPrimary = null;
    appState.onlyProblems = false;
    appState.showDrift = false;
    appState.showDocs = false;
    await reloadModel(false);
    showToast(t(appState.lang, "layout.reset_ok"));
  }

  return { persistLayout, setTheme, toggleTheme, setLanguage, resetLayout };
}
