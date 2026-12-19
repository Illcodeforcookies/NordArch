import { esc, t } from "./i18n.js";

function totalFindings(report) {
  if (!report) return 0;
  return (
    (report.unused_file_count || 0) +
    (report.unused_symbol_count || 0) +
    (report.deprecated_block_count || 0)
  );
}

function matchesNeedle(needle, parts) {
  if (!needle) return true;
  return parts.some((p) => String(p || "").toLowerCase().includes(needle));
}

export async function loadCleanupState(appState, syncView) {
  appState.cleanupState = { loading: true, error: null, report: appState.cleanupState?.report || null };
  syncView();
  try {
    const res = await fetch("/api/cleanup", { cache: "no-store" });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    appState.cleanupState = { loading: false, error: null, report: data };
  } catch (err) {
    appState.cleanupState = { loading: false, error: err.message, report: null };
  }
  syncView();
}

function buildCleanupAiPrompt(report, lang = "sv") {
  const isEn = lang === "en";
  if (!report || totalFindings(report) === 0) return "";
  const lines = [
    isEn
      ? `Cleanup review for ${report.project} (soft hints — verify before deleting):`
      : `Städgenomgång för ${report.project} (mjuka tips — verifiera före radering):`,
  ];

  const files = report.unused_files || [];
  if (files.length > 0) {
    lines.push(isEn ? "\nPossibly unused files:" : "\nTroligen oanvända filer:");
    for (const f of files.slice(0, 15)) {
      const blk = f.block_id || "-";
      lines.push(`- ${f.path} [${blk}] (${f.lines} ${isEn ? "lines" : "rader"})`);
    }
    if (files.length > 15) {
      lines.push(isEn ? `- (+${files.length - 15} more; run nordarch cleanup --json)` : `- (+${files.length - 15} fler; kör nordarch cleanup --json)`);
    }
  }

  const syms = report.unused_symbols || [];
  if (syms.length > 0) {
    lines.push(isEn ? "\nPossibly unused public symbols:" : "\nTroligen oanvända publika delar:");
    for (const s of syms.slice(0, 15)) {
      const blk = s.block_id || "-";
      lines.push(`- ${s.path}:${s.line} [${blk}] ${s.kind} ${s.name}`);
    }
    if (syms.length > 15) {
      lines.push(isEn ? `- (+${syms.length - 15} more; run nordarch cleanup --json)` : `- (+${syms.length - 15} fler; kör nordarch cleanup --json)`);
    }
  }

  const deps = report.deprecated_blocks || [];
  if (deps.length > 0) {
    lines.push(isEn ? "\nDeprecated blocks:" : "\nUtgående byggklossar:");
    for (const b of deps.slice(0, 10)) {
      const note = b.ready_to_delete
        ? (isEn ? "ready to delete" : "redo att radera")
        : (isEn ? `${b.caller_count} callers: ${(b.callers || []).join(", ")}` : `${b.caller_count} anropare: ${(b.callers || []).join(", ")}`);
      lines.push(`- ${b.id} [${b.zone}] (${note})`);
    }
  }

  lines.push(
    isEn
      ? "\nRule: Before deleting anything, inspect the file, check dynamic calls/config/tests/reflection, run tests, and re-run `nordarch cleanup` + `nordarch check`."
      : "\nRegel: Innan du tar bort något ska du läsa filen, kontrollera dynamiska anrop/konfiguration/tester/reflektion, köra testerna och sedan `nordarch cleanup` + `nordarch check`."
  );
  return lines.join("\n");
}

function renderHeader(report, loading, lang) {
  const total = totalFindings(report);
  const title = report ? t(lang, "cleanup.title", { n: total }) : t(lang, "cleanup.title_plain");
  return `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "cleanup.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(title)}</h2>
      <div class="cleanup-head-btns">
        <button id="btn-refresh-cleanup" type="button" class="ghost-btn"${loading ? " disabled" : ""}>${esc(t(lang, "cleanup.refresh"))}</button>
        <button id="btn-close-cleanup" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
    </div>
    <p class="panel-summary">${esc(t(lang, "cleanup.desc"))}</p>
  </div>`;
}

export function renderCleanupPanel(panelEl, cleanupState, model, lang, handlers, filterQuery = "") {
  const { loading = false, error = null, report = null } = cleanupState || {};
  const ro = Boolean(model?.read_only);
  const roAttr = ro ? ` disabled title="${esc(t(lang, "action.readonly_hint"))}"` : "";
  const header = renderHeader(report, loading, lang);

  if (loading && !report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "cleanup.loading"))}</p>`;
    panelEl.querySelector("#btn-close-cleanup")?.addEventListener("click", () => handlers.onCloseCleanup());
    return;
  }
  if (error) {
    panelEl.innerHTML = `${header}<div class="finding-card red">${esc(error)}</div>`;
    panelEl.querySelector("#btn-close-cleanup")?.addEventListener("click", () => handlers.onCloseCleanup());
    panelEl.querySelector("#btn-refresh-cleanup")?.addEventListener("click", () => handlers.onRefreshCleanup());
    return;
  }
  if (!report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "cleanup.empty"))}</p>`;
    panelEl.querySelector("#btn-close-cleanup")?.addEventListener("click", () => handlers.onCloseCleanup());
    panelEl.querySelector("#btn-refresh-cleanup")?.addEventListener("click", () => handlers.onRefreshCleanup());
    return;
  }

  const total = totalFindings(report);
  const filterVal = filterQuery || "";
  const needle = filterVal.trim().toLowerCase();

  const files = (report.unused_files || []).filter((f) => matchesNeedle(needle, [f.path, f.block_id, f.zone_id]));
  const syms = (report.unused_symbols || []).filter((s) => matchesNeedle(needle, [s.name, s.signature, s.path, s.block_id, s.kind]));
  const deps = (report.deprecated_blocks || []).filter((b) => matchesNeedle(needle, [b.id, b.zone, ...(b.callers || [])]));
  const allowed = (report.allowed_unused || []).filter((k) => matchesNeedle(needle, [k]));

  const summaryHtml = `<div class="section-block">
    <div class="cleanup-summary-row">
      <span class="tag">${esc(t(lang, "cleanup.sum_files", { n: report.unused_file_count || 0 }))}</span>
      <span class="tag">${esc(t(lang, "cleanup.sum_symbols", { n: report.unused_symbol_count || 0 }))}</span>
      <span class="tag">${esc(t(lang, "cleanup.sum_deprecated", { n: report.deprecated_block_count || 0 }))}</span>
    </div>
    <div class="cleanup-actions-row">
      <button id="btn-copy-cleanup-prompt" type="button" class="primary-btn"${total === 0 ? " disabled" : ""}>${esc(t(lang, "cleanup.copy_prompt"))}</button>
    </div>
    <input id="cleanup-filter-input" class="mission-input" type="search" value="${esc(filterVal)}" placeholder="${esc(t(lang, "cleanup.filter_ph"))}" aria-label="${esc(t(lang, "cleanup.filter_ph"))}" />
  </div>`;

  const filesHtml = files.length
    ? files.map((f) => `<div class="cleanup-card">
        <div class="file-row">
          <button type="button" class="loc-btn btn-copy-loc file-path" data-copy-path="${esc(f.path)}" data-copy-line="1" title="${esc(t(lang, "loc.copy_title"))}">${esc(f.path)}</button>
          <span class="file-lines">${esc(t(lang, "docs.lines", { n: f.lines }))}</span>
        </div>
        <div class="cleanup-card-foot">
          <div class="chip-list">
            ${f.block_id ? `<button type="button" class="link-chip" data-jump="${esc(f.block_id)}">${esc(f.block_id)}</button>` : `<span class="tag">-</span>`}
            <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(f.path)}" data-open-line="1" title="${esc(t(lang, "loc.open_title"))}">↗</button>
          </div>
          <button type="button" class="ghost-btn finding-dismiss-btn" data-allow-unused="${esc(f.allow_key)}"${roAttr}>${esc(t(lang, "cleanup.allow_btn"))}</button>
        </div>
      </div>`).join("")
    : `<p class="panel-summary">${esc(t(lang, needle ? "cleanup.no_match" : "cleanup.files_empty"))}</p>`;

  const symsHtml = syms.length
    ? syms.map((s) => `<div class="cleanup-card">
        <div class="contract-card-head">
          <button type="button" class="contract-line loc-btn btn-copy-loc" data-copy-path="${esc(s.path)}" data-copy-line="${s.line}" title="${esc(t(lang, "loc.copy_title"))}">L${s.line}</button>
          <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(s.path)}" data-open-line="${s.line}" title="${esc(t(lang, "loc.open_title"))}">↗</button>
          <span class="tag">${esc(s.kind)}</span>
          <strong class="contract-name">${esc(s.name)}</strong>
        </div>
        <code class="contract-sig">${esc(s.signature)}</code>
        <div class="cleanup-card-foot">
          <div class="chip-list">
            ${s.block_id ? `<button type="button" class="link-chip" data-jump="${esc(s.block_id)}">${esc(s.block_id)}</button>` : ""}
            <span class="file-path cleanup-subpath" title="${esc(s.path)}">${esc(s.path)}</span>
          </div>
          <button type="button" class="ghost-btn finding-dismiss-btn" data-allow-unused="${esc(s.allow_key)}"${roAttr}>${esc(t(lang, "cleanup.allow_btn"))}</button>
        </div>
      </div>`).join("")
    : `<p class="panel-summary">${esc(t(lang, needle ? "cleanup.no_match" : "cleanup.symbols_empty"))}</p>`;

  const depsHtml = deps.length
    ? deps.map((b) => {
        const badge = b.ready_to_delete
          ? `<span class="badge badge-health green">${esc(t(lang, "cleanup.ready_delete"))}</span>`
          : `<span class="badge badge-health yellow">${esc(t(lang, "cleanup.callers_n", { n: b.caller_count }))}</span>`;
        const callerChips = (b.callers || []).length
          ? `<div class="chip-list">${b.callers.map((c) => `<button type="button" class="link-chip" data-jump="${esc(c)}">${esc(c)}</button>`).join("")}</div>`
          : "";
        return `<div class="cleanup-card">
          <div class="panel-title-row">
            <button type="button" class="link-chip" data-jump="${esc(b.id)}">${esc(b.id)}</button>
            ${badge}
          </div>
          <div class="panel-summary">${esc(t(lang, "cleanup.block_meta", { zone: b.zone, files: b.file_count }))}</div>
          ${callerChips}
        </div>`;
      }).join("")
    : `<p class="panel-summary">${esc(t(lang, needle ? "cleanup.no_match" : "cleanup.deprecated_empty"))}</p>`;

  const allowedSection = (report.allowed_unused || []).length
    ? `<div class="section-block">
        <h3 class="section-title">${esc(t(lang, "cleanup.allowed_title", { n: report.allowed_unused.length }))}</h3>
        ${allowed.map((k) => `<div class="cleanup-card cleanup-allowed-row">
          <span class="file-path" title="${esc(k)}">${esc(k)}</span>
          <button type="button" class="ghost-btn finding-dismiss-btn" data-restore-unused="${esc(k)}"${roAttr}>${esc(t(lang, "cleanup.restore_btn"))}</button>
        </div>`).join("")}
      </div>`
    : "";

  const cleanBanner = total === 0
    ? `<div class="finding-card green">${esc(t(lang, "cleanup.all_clean"))}</div>`
    : "";

  panelEl.innerHTML = `${header}${summaryHtml}${cleanBanner}
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "cleanup.files_title", { n: files.length }))}</h3>
      ${filesHtml}
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "cleanup.symbols_title", { n: syms.length }))}</h3>
      ${symsHtml}
    </div>
    <div class="section-block">
      <h3 class="section-title">${esc(t(lang, "cleanup.deprecated_title", { n: deps.length }))}</h3>
      ${depsHtml}
    </div>
    ${allowedSection}`;

  panelEl.querySelector("#btn-close-cleanup")?.addEventListener("click", () => handlers.onCloseCleanup());
  panelEl.querySelector("#btn-refresh-cleanup")?.addEventListener("click", () => handlers.onRefreshCleanup());
  panelEl.querySelector("#btn-copy-cleanup-prompt")?.addEventListener("click", () => {
    const text = buildCleanupAiPrompt(report, lang);
    if (text) handlers.onCopyMission(text);
  });
  const filterInp = panelEl.querySelector("#cleanup-filter-input");
  filterInp?.addEventListener("input", () => {
    const pos = filterInp.selectionStart ?? filterInp.value.length;
    handlers.onCleanupFilterChange(filterInp.value);
    renderCleanupPanel(panelEl, cleanupState, model, lang, handlers, filterInp.value);
    const nextInp = panelEl.querySelector("#cleanup-filter-input");
    if (nextInp) {
      nextInp.focus();
      nextInp.setSelectionRange(pos, pos);
    }
  });
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onSelectBlock(btn.getAttribute("data-jump")));
  });
  panelEl.querySelectorAll(".btn-copy-loc").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onCopyLoc?.(btn.getAttribute("data-copy-path"), Number(btn.getAttribute("data-copy-line") || 1));
    });
  });
  panelEl.querySelectorAll(".btn-open-loc").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onOpenLoc?.(btn.getAttribute("data-open-path"), Number(btn.getAttribute("data-open-line") || 1));
    });
  });
  panelEl.querySelectorAll("[data-allow-unused]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onAllowUnused(btn.getAttribute("data-allow-unused")));
  });
  panelEl.querySelectorAll("[data-restore-unused]").forEach((btn) => {
    btn.addEventListener("click", () => handlers.onRestoreUnused(btn.getAttribute("data-restore-unused")));
  });
}
