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

export function renderContractsTabHtml(block, bundle, filterQuery, loading, error, lang) {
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
                    <span class="contract-line">L${m.line}</span>
                    <span class="tag">${esc(m.kind)}</span>
                    <code class="contract-sig">${esc(m.signature)}</code>
                  </div>`
                )
                .join("")}</div>`
            : "";
          return `<div class="contract-card">
            <div class="contract-card-head">
              <span class="contract-line">L${c.line}</span>
              <span class="tag">${esc(c.kind)}</span>
              <strong class="contract-name">${esc(c.name)}</strong>
            </div>
            <code class="contract-sig">${esc(c.signature)}</code>
            ${c.doc ? `<div class="contract-doc">${esc(c.doc)}</div>` : ""}
            ${membersHtml}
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
