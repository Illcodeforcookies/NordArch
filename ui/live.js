import { t } from "./i18n.js";
import { copyTextToClipboard } from "./prompt.js";

export function createLiveController({
  intervalMs = 2500,
  shouldDefer = () => false,
  onChange,
  onStatusChange,
}) {
  let enabled = true;
  let lastFingerprint = null;
  let pendingReload = false;
  let timer = null;
  let inFlight = false;

  async function pollOnce() {
    if (!enabled || document.hidden || inFlight) return;
    inFlight = true;
    try {
      const res = await fetch("/api/fingerprint", { cache: "no-store" });
      if (!res.ok) return;
      const data = await res.json();
      const nextFp = data?.fingerprint;
      if (!nextFp) return;
      if (lastFingerprint === null) {
        lastFingerprint = nextFp;
        return;
      }
      if (nextFp !== lastFingerprint) {
        if (shouldDefer()) {
          pendingReload = true;
          return;
        }
        lastFingerprint = nextFp;
        pendingReload = false;
        await onChange?.(nextFp);
      }
    } catch (err) {
      console.debug("live poll skipped:", err);
    } finally {
      inFlight = false;
    }
  }

  function flushPending() {
    if (!enabled || !pendingReload || shouldDefer()) return;
    pendingReload = false;
    pollOnce();
  }

  function setEnabled(next) {
    enabled = Boolean(next);
    if (enabled && pendingReload && !shouldDefer()) {
      flushPending();
    } else if (enabled) {
      pollOnce();
    }
    onStatusChange?.(enabled);
  }

  function toggle() {
    setEnabled(!enabled);
    return enabled;
  }

  function start() {
    if (timer !== null) return;
    pollOnce();
    timer = setInterval(pollOnce, intervalMs);
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden && enabled) {
        pollOnce();
      }
    });
    onStatusChange?.(enabled);
  }

  function syncBaseline(nextFp) {
    if (nextFp) lastFingerprint = nextFp;
  }

  async function syncFromServer() {
    try {
      const res = await fetch("/api/fingerprint", { cache: "no-store" });
      if (!res.ok) return;
      const data = await res.json();
      if (data?.fingerprint) lastFingerprint = data.fingerprint;
    } catch (err) {
      console.debug("live sync failed:", err);
    }
  }

  return {
    start,
    toggle,
    setEnabled,
    flushPending,
    pollNow: pollOnce,
    syncBaseline,
    syncFromServer,
    isEnabled: () => enabled,
    hasPending: () => pendingReload,
  };
}

export async function copyLocation(path, line, lang, showToast) {
  const loc = line ? `${path}:${line}` : path;
  window.__NORDARCH_LAST_LOC__ = loc;
  const ok = await copyTextToClipboard(loc);
  showToast?.(t(lang, ok ? "loc.copied" : "loc.copy_blocked", { loc }));
  return loc;
}

export async function openInEditor(path, line, lang, showToast) {
  const lineNum = Number(line) > 0 ? Number(line) : 1;
  try {
    const res = await fetch("/api/open", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ path, line: lineNum }),
    });
    if (!res.ok) {
      const txt = await res.text();
      showToast?.(t(lang, "loc.open_error", { msg: txt || `HTTP ${res.status}` }));
      return null;
    }
    const data = await res.json();
    window.__NORDARCH_LAST_OPEN__ = data;
    if (data.launched) {
      showToast?.(t(lang, "loc.opened", { loc: data.location }));
    } else {
      await copyTextToClipboard(data.location);
      window.__NORDARCH_LAST_LOC__ = data.location;
      showToast?.(t(lang, "loc.open_uri_fallback", { loc: data.location }));
    }
    return data;
  } catch (err) {
    showToast?.(t(lang, "loc.open_error", { msg: err.message }));
    return null;
  }
}
