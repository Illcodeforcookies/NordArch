import { esc, t } from "./i18n.js";

export async function fetchBlockContracts(blockId, includeNeighbors, cache) {
  if (!blockId) return null;
  const existing = cache?.[blockId];
  if (existing && (!includeNeighbors || existing.hasNeighbors)) {
    return existing.bundle;
  }
  const qNeighbors = includeNeighbors ? "1" : "0";
  const url = `/api/contracts?target=${encodeURIComponent(blockId)}&neighbors=${qNeighbors}`;
  const res = await fetch(url, { cache: "no-store" });
  if (!res.ok) {
    const txt = await res.text();
    throw new Error(txt || `HTTP ${res.status}`);
  }
  const bundle = await res.json();
  if (cache) {
    cache[blockId] = { bundle, hasNeighbors: Boolean(includeNeighbors) };
  }
  return bundle;
}

function matchesFilter(needle, item, members) {
  if (!needle) return true;
  if ((item.name || "").toLowerCase().includes(needle)) return true;
  if ((item.signature || "").toLowerCase().includes(needle)) return true;
  if ((item.doc || "").toLowerCase().includes(needle)) return true;
  return members.some(
    (m) =>
      (m.name || "").toLowerCase().includes(needle) ||
      (m.signature || "").toLowerCase().includes(needle)
  );
}

export async function fetchSymbolRefs(blockId, symbolName, cache) {
  if (!blockId || !symbolName) return null;
  const key = `${blockId}::${symbolName}`;
  if (cache?.[key]) return cache[key];
  const url = `/api/refs?symbol=${encodeURIComponent(symbolName)}&block=${encodeURIComponent(blockId)}`;
  const res = await fetch(url, { cache: "no-store" });
  if (!res.ok) {
    const txt = await res.text();
    throw new Error(txt || `HTTP ${res.status}`);
  }
  const data = await res.json();
  if (cache) cache[key] = data;
  return data;
}

function renderInlineRefsBox(refsReport, loading, lang) {
  if (loading && !refsReport) {
    return `<div class="contract-refs-box"><span class="panel-summary">${esc(t(lang, "contracts.refs_loading"))}</span></div>`;
  }
  const refs = refsReport?.references || [];
  if (refs.length === 0) {
    return `<div class="contract-refs-box"><span class="panel-summary">${esc(t(lang, "contracts.used_by_none"))}</span></div>`;
  }
  const rows = refs
    .map((r) => {
      const chip = r.block_id
        ? `<button type="button" class="link-chip" data-jump="${esc(r.block_id)}">${esc(r.block_id)}</button>`
        : "";
      return `<div class="contract-ref-row">
        <div class="contract-ref-top">
          ${chip}
          <span class="tag">${esc(r.ref_kind)}</span>
          <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(r.path)}" data-open-line="1" title="${esc(t(lang, "loc.open_title"))}">↗</button>
        </div>
        <button type="button" class="loc-btn btn-copy-loc contract-ref-path" data-copy-path="${esc(r.path)}" data-copy-line="1" title="${esc(t(lang, "loc.copy_title"))}">${esc(r.path)}</button>
      </div>`;
    })
    .join("");
  return `<div class="contract-refs-box">
    <div class="contract-refs-title">${esc(t(lang, "contracts.used_by", { n: refs.length }))}</div>
    ${rows}
  </div>`;
}

export function renderContractsTabHtml(block, bundle, filterQuery, loading, error, lang, refsState = {}) {
  const { expandedRefKey = null, refsCache = {}, refsLoading = false } = refsState;
  const filterVal = filterQuery || "";
  const needle = filterVal.trim().toLowerCase();
  const searchBox = `<div class="section-block">
    <input id="contracts-filter-input" class="mission-input" type="search" value="${esc(filterVal)}" placeholder="${esc(t(lang, "contracts.filter_ph"))}" aria-label="${esc(t(lang, "contracts.filter_ph"))}" />
  </div>`;

  if (loading && !bundle) {
    return `${searchBox}<p class="panel-summary">${esc(t(lang, "contracts.loading"))}</p>`;
  }
  if (error) {
    return `${searchBox}<div class="finding-card red">${esc(error)}</div>`;
  }
  const rep = bundle?.block;
  if (!rep) {
    return `${searchBox}<p class="panel-summary">${esc(t(lang, "contracts.empty"))}</p>`;
  }
  const filesWithContracts = (rep.files || []).filter((f) => (f.contracts || []).length > 0);
  if (filesWithContracts.length === 0) {
    return `${searchBox}<p class="panel-summary">${esc(t(lang, "contracts.empty"))}</p>`;
  }

  let shownCount = 0;
  const fileBlocks = filesWithContracts
    .map((f) => {
      const itemsHtml = (f.contracts || [])
        .map((c) => {
          const allMembers = c.members || [];
          if (!matchesFilter(needle, c, allMembers)) return "";
          shownCount += 1;
          const visibleMembers = !needle || (c.name || "").toLowerCase().includes(needle) || (c.signature || "").toLowerCase().includes(needle)
            ? allMembers
            : allMembers.filter(
                (m) =>
                  (m.name || "").toLowerCase().includes(needle) ||
                  (m.signature || "").toLowerCase().includes(needle)
              );
          const membersHtml = visibleMembers.length
            ? `<div class="contract-members">${visibleMembers
                .map(
                  (m) => `<div class="contract-member-row">
                    <button type="button" class="contract-line loc-btn btn-copy-loc" data-copy-path="${esc(f.path)}" data-copy-line="${m.line}" title="${esc(t(lang, "loc.copy_title"))}">L${m.line}</button>
                    <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(f.path)}" data-open-line="${m.line}" title="${esc(t(lang, "loc.open_title"))}">↗</button>
                    <span class="tag">${esc(m.kind)}</span>
                    <code class="contract-sig">${esc(m.signature)}</code>
                  </div>`
                )
                .join("")}</div>`
            : "";
          const usage = (f.usages || []).find((u) => u.name === c.name && u.line === c.line);
          const refCount = usage ? usage.ref_count : 0;
          const unusedBadge =
            usage?.status === "possibly_unused"
              ? `<span class="unused-tip-badge">▲ ${esc(t(lang, "contracts.unused_tip"))}</span>`
              : "";
          const refKey = `${block.id}::${c.name}`;
          const isExpanded = expandedRefKey === refKey;
          const refsBoxHtml = isExpanded ? renderInlineRefsBox(refsCache[refKey], refsLoading, lang) : "";
          return `<div class="contract-card">
            <div class="contract-card-head">
              <button type="button" class="contract-line loc-btn btn-copy-loc" data-copy-path="${esc(f.path)}" data-copy-line="${c.line}" title="${esc(t(lang, "loc.copy_title"))}">L${c.line}</button>
              <button type="button" class="loc-open-btn btn-open-loc" data-open-path="${esc(f.path)}" data-open-line="${c.line}" title="${esc(t(lang, "loc.open_title"))}">↗</button>
              <span class="tag">${esc(c.kind)}</span>
              <strong class="contract-name">${esc(c.name)}</strong>
              ${unusedBadge}
              <button type="button" class="ref-count-btn btn-show-refs" data-ref-symbol="${esc(c.name)}" data-ref-block="${esc(block.id)}" aria-expanded="${isExpanded ? "true" : "false"}">↳ ${refCount}</button>
            </div>
            <code class="contract-sig">${esc(c.signature)}</code>
            ${c.doc ? `<div class="contract-doc">${esc(c.doc)}</div>` : ""}
            ${membersHtml}
            ${refsBoxHtml}
          </div>`;
        })
        .filter(Boolean)
        .join("");

      if (!itemsHtml) return "";
      const lock = f.is_facade ? "🔒 " : "";
      return `<div class="section-block">
        <div class="file-row">
          <span class="file-path" title="${esc(f.path)}">${lock}${esc(f.path)}</span>
          <span class="file-lines">${f.lines}</span>
        </div>
        <div class="contracts-list">${itemsHtml}</div>
      </div>`;
    })
    .filter(Boolean)
    .join("");

  if (!shownCount) {
    return `${searchBox}<p class="panel-summary">${esc(t(lang, "contracts.no_match"))}</p>`;
  }

  return `${searchBox}<div class="panel-summary">${esc(
    t(lang, "contracts.summary", {
      contracts: rep.contract_count || 0,
      members: rep.member_count || 0,
    })
  )}</div>${fileBlocks}`;
}

export function formatNeighborContractsForPrompt(bundle, lang = "sv") {
  const neighbors = bundle?.neighbors || [];
  if (neighbors.length === 0) return [];
  const isEn = lang === "en";
  const lines = [];
  let totalItems = 0;
  let omittedBlocks = 0;

  for (const nb of neighbors) {
    const bid = nb.block_id || nb.target;
    const items = [];
    for (const f of nb.files || []) {
      for (const c of f.contracts || []) {
        items.push(`L${c.line} ${c.signature}`);
      }
    }
    if (items.length === 0) continue;
    if (totalItems >= 18) {
      omittedBlocks += 1;
      continue;
    }
    const maxForBlock = Math.min(6, 18 - totalItems);
    const shown = items.slice(0, maxForBlock);
    const extra = items.length > shown.length ? ` (+${items.length - shown.length}: nordarch api ${bid})` : "";
    lines.push(`- ${bid}: ${shown.join(" | ")}${extra}`);
    totalItems += shown.length;
  }
  if (omittedBlocks > 0) {
    lines.push(isEn ? `- (+${omittedBlocks} more neighbors; run nordarch api <block>)` : `- (+${omittedBlocks} fler grannar; kör nordarch api <kloss>)`);
  }
  return lines;
}

export async function toggleSymbolRefsState(appState, blockId, symbolName, syncView, showToast) {
  const key = `${blockId}::${symbolName}`;
  if (appState.expandedRefKey === key) {
    appState.expandedRefKey = null;
    syncView();
    return;
  }
  appState.expandedRefKey = key;
  if (!appState.refsCache[key]) {
    appState.refsLoading = true;
    syncView();
    try {
      await fetchSymbolRefs(blockId, symbolName, appState.refsCache);
    } catch (err) {
      showToast?.(err.message);
    } finally {
      appState.refsLoading = false;
    }
  }
  syncView();
}

export async function ensureBlockContractsState(appState, blockId, syncView) {
  if (!blockId) return;
  const cached = appState.contractsCache[blockId];
  if (cached?.hasNeighbors) return;
  appState.contractsLoading = true;
  appState.contractsError = null;
  syncView();
  try {
    await fetchBlockContracts(blockId, true, appState.contractsCache);
  } catch (err) {
    appState.contractsError = err.message;
  } finally {
    appState.contractsLoading = false;
    syncView();
  }
}

export async function refreshOpenContractViews(appState, syncView, showToast) {
  if (appState.blockTab !== "contracts" || appState.selectedBlockIds.length === 0) return;
  const bid = appState.selectedBlockIds[0];
  await ensureBlockContractsState(appState, bid, syncView);
  if (appState.expandedRefKey && appState.expandedRefKey.startsWith(`${bid}::`)) {
    const sym = appState.expandedRefKey.slice(bid.length + 2);
    appState.refsLoading = true;
    syncView();
    try {
      await fetchSymbolRefs(bid, sym, appState.refsCache);
    } catch (err) {
      showToast?.(err.message);
    } finally {
      appState.refsLoading = false;
      syncView();
    }
  }
}

export function bindPanelLocationAndRefEvents(panelEl, handlers) {
  panelEl.querySelectorAll(".btn-copy-loc").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onCopyLoc?.(btn.getAttribute("data-copy-path"), Number(btn.getAttribute("data-copy-line") || 0));
    });
  });
  panelEl.querySelectorAll(".btn-open-loc").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onOpenLoc?.(btn.getAttribute("data-open-path"), Number(btn.getAttribute("data-open-line") || 1));
    });
  });
  panelEl.querySelectorAll(".btn-show-refs").forEach((btn) => {
    btn.addEventListener("click", () => {
      handlers.onToggleRefs?.(btn.getAttribute("data-ref-block"), btn.getAttribute("data-ref-symbol"));
    });
  });
}
