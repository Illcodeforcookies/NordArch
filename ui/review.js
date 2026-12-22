import { esc, findingIcon, localizeFindingMsg, t } from "./i18n.js";

let reviewReqSeq = 0;

function normalizeVerdict(raw) {
  return raw === "block" || raw === "warn" ? raw : "ok";
}

function verdictGlyph(verdict) {
  return verdict === "block" ? "✕" : verdict === "warn" ? "▲" : "✓";
}

function impactKey(impact) {
  if (impact === "breaking") return "review.impact_breaking";
  if (impact === "changed") return "review.impact_changed";
  return "review.impact_added";
}

function changeKindKey(change) {
  if (change === "removed") return "review.change_removed";
  if (change === "signature_changed") return "review.change_signature_changed";
  if (change === "member_removed") return "review.change_member_removed";
  if (change === "member_changed") return "review.change_member_changed";
  if (change === "member_added") return "review.change_member_added";
  return "review.change_added";
}

function contractLabel(c) {
  if (c.member) return c.symbol ? `${c.symbol}.${c.member}` : c.member;
  return c.symbol || c.path || c.block_id || "—";
}

function extractTestInfo(report) {
  const untestedBlocks = report?.untested_touched_blocks || [];
  const tests = [];
  const seen = new Set();
  for (const grp of report?.affected_tests || []) {
    const blockId = grp.block_id || "";
    for (const tl of grp.tests || []) {
      const key = `${blockId}::${tl.path}`;
      if (!tl.path || seen.has(key)) continue;
      seen.add(key);
      tests.push({ path: tl.path, block_id: blockId, match_kind: tl.match_kind || "" });
    }
  }
  return { untestedBlocks, tests };
}

function getReviewCounts(report) {
  const diff = report?.diff || {};
  return {
    breaking: report?.breaking_contract_count ?? 0,
    changed: report?.changed_contract_count ?? 0,
    added: report?.added_contract_count ?? 0,
    newRed: report?.new_red_count ?? 0,
    newYellow: report?.new_yellow_count ?? 0,
    newEdges: (diff.edges_added || []).length,
    untested: (report?.untested_touched_blocks || []).length,
  };
}

export async function loadReviewState(appState, syncView) {
  const base = String(appState.reviewBaseRef || "").trim();
  const startProject = appState.model?.project || "";
  const reqId = ++reviewReqSeq;
  const prev = appState.reviewState || {};
  appState.reviewState = {
    loading: true,
    error: null,
    available: true,
    baseRef: base || prev.baseRef || null,
    reasonCode: null,
    reason: null,
    report: prev.report && (!base || prev.report.base_ref === base) ? prev.report : null,
  };
  syncView();
  try {
    const url = base ? `/api/review?base=${encodeURIComponent(base)}` : "/api/review";
    const res = await fetch(url, { cache: "no-store" });
    const data = await res.json().catch(() => ({}));
    if (reqId !== reviewReqSeq || (appState.model?.project || "") !== startProject) return;
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    if (data.available === false) {
      appState.reviewState = {
        loading: false,
        error: null,
        available: false,
        baseRef: data.base_ref || base || null,
        reasonCode: data.reason_code || null,
        reason: data.reason || "",
        report: null,
      };
    } else {
      const report = data.report || null;
      appState.reviewState = {
        loading: false,
        error: null,
        available: true,
        baseRef: report?.base_ref || base || null,
        reasonCode: null,
        reason: null,
        report,
      };
    }
  } catch (err) {
    if (reqId !== reviewReqSeq || (appState.model?.project || "") !== startProject) return;
    appState.reviewState = {
      loading: false,
      error: err.message,
      available: false,
      baseRef: base || null,
      reasonCode: null,
      reason: null,
      report: null,
    };
  }
  syncView();
}

function buildReviewBacklashPrompt(report, lang = "sv") {
  if (!report) return "";
  const isEn = lang === "en";
  const verdict = normalizeVerdict(report.verdict);
  const project = report.project || "NordArch";
  const baseRef = report.base_ref || "main";
  const counts = getReviewCounts(report);
  const contracts = (report.contract_changes || []).filter(
    (c) => c.impact === "breaking" || c.impact === "changed"
  );
  const findings = report.diff?.findings_added || [];
  const edges = report.diff?.edges_added || [];
  const untestedBlocks = report.untested_touched_blocks || [];

  const head = verdict === "ok"
    ? (isEn ? `REVIEW SUMMARY (${project} vs ${baseRef}) — Verdict: OK` : `GRANSKNINGSSAMMANFATTNING (${project} mot ${baseRef}) — Utlåtande: OK`)
    : (isEn ? `REVIEW FIX TASK (${project} vs ${baseRef}) — Verdict: ${verdict.toUpperCase()}` : `BAKLÄXA / GRANSKNING (${project} mot ${baseRef}) — Utlåtande: ${verdict.toUpperCase()}`);
  const summary = isEn
    ? `Summary: ${counts.breaking} breaking, ${counts.changed} changed, ${counts.newRed} new red, ${counts.newYellow} new yellow, ${counts.newEdges} new edges, ${counts.untested} untested.`
    : `Sammanfattning: ${counts.breaking} brutna, ${counts.changed} ändrade, ${counts.newRed} nya röda, ${counts.newYellow} nya gula, ${counts.newEdges} nya pilar, ${counts.untested} otestade.`;
  const lines = [head, summary];

  if (contracts.length > 0) {
    lines.push(isEn ? "\nBreaking / changed public contracts:" : "\nBrutna / ändrade publika kontrakt:");
    for (const c of contracts) {
      const before = c.base_signature || (isEn ? "<none>" : "<ingen>");
      const after = c.current_signature || (isEn ? "<removed>" : "<borttagen>");
      const loc = c.path ? ` (${c.path})` : "";
      const callers = (c.callers || []).length
        ? (isEn ? ` | callers: ${c.callers.join(", ")}` : ` | anropas av: ${c.callers.join(", ")}`)
        : "";
      lines.push(`- [${String(c.impact).toUpperCase()} / ${c.change || c.impact}] ${c.block_id || "-"} :: ${contractLabel(c)}${loc}: ${before} -> ${after}${callers}`);
    }
  }
  if (findings.length > 0) {
    lines.push(isEn ? "\nNew architecture findings:" : "\nNya arkitekturfynd:");
    for (const f of findings) {
      const where = f.block_id || f.path || "-";
      lines.push(`- [${String(f.severity).toUpperCase()}] ${where} (${f.rule}): ${localizeFindingMsg(f.rule, f.message, lang)}`);
    }
  }
  if (edges.length > 0) {
    lines.push(isEn ? "\nNew dependencies:" : "\nNya beroenden:");
    for (const e of edges) {
      lines.push(`- ${e.from} -> ${e.to}${e.has_violation ? (isEn ? " [VIOLATION]" : " [REGELBROTT]") : ""}`);
    }
  }
  if (untestedBlocks.length > 0) {
    lines.push(
      isEn
        ? `\nAffected blocks missing tests: ${untestedBlocks.join(", ")}`
        : `\nBerörda byggklossar utan testtäckning: ${untestedBlocks.join(", ")}`
    );
  }
  if (verdict === "ok") {
    lines.push(
      isEn
        ? `\nStatus: Clean against ${baseRef}. No fix actions required.`
        : `\nStatus: Rent mot ${baseRef}. Inga åtgärder krävs.`
    );
  } else {
    lines.push(
      isEn
        ? `\nRule: Read the affected files before editing. Fix the root causes of breaking contracts, rule violations, and missing test coverage, run the tests, and verify with \`nordarch check --strict\` and \`nordarch review --base ${baseRef} --strict\`.`
        : `\nRegel: Läs berörda filer före redigering. Åtgärda orsakerna till brutna kontrakt, regelbrott och saknad testtäckning, kör testerna och verifiera med \`nordarch check --strict\` samt \`nordarch review --base ${baseRef} --strict\`.`
    );
  }
  return lines.join("\n");
}

function bindReviewChrome(panelEl, handlers) {
  panelEl.querySelector("#btn-close-review")?.addEventListener("click", () => handlers.onCloseReview());
  panelEl.querySelector("#btn-refresh-review")?.addEventListener("click", () => handlers.onRefreshReview());
  const baseInput = panelEl.querySelector("#review-base-input");
  const applyBase = () => handlers.onSetReviewBase((baseInput?.value || "").trim());
  panelEl.querySelector("#btn-review-apply-base")?.addEventListener("click", applyBase);
  baseInput?.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter") {
      ev.preventDefault();
      applyBase();
    }
  });
  panelEl.querySelectorAll("[data-jump]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.getAttribute("data-jump");
      if (target) handlers.onSelectBlock(target);
    });
  });
}

function renderSummaryChips(counts, lang) {
  const specs = [
    ["breaking", "review.sum_breaking", "red"],
    ["changed", "review.sum_changed", "yellow"],
    ["added", "review.sum_added", "green"],
    ["newRed", "review.sum_new_red", "red"],
    ["newYellow", "review.sum_new_yellow", "yellow"],
    ["newEdges", "review.sum_new_edges", "neutral"],
    ["untested", "review.sum_untested", "yellow"],
  ];
  const pills = specs
    .filter(([key]) => counts[key] > 0)
    .map(([key, i18nKey, tone]) => `<span class="tag${tone === "neutral" ? "" : ` review-chip-${tone}`}">${esc(t(lang, i18nKey, { n: counts[key] }))}</span>`);
  return pills.length ? `<div class="review-chips">${pills.join("")}</div>` : "";
}

function renderContractCard(c, lang) {
  const impact = c.impact === "breaking" || c.impact === "changed" ? c.impact : "added";
  const ownerBtn = c.block_id
    ? `<button type="button" class="link-chip" data-jump="${esc(c.block_id)}">${esc(c.block_id)}</button>`
    : "";
  const oldSig = c.base_signature ? `<div class="review-sig-old">− ${esc(c.base_signature)}</div>` : "";
  const newSig = c.current_signature
    ? `<div class="review-sig-new">+ ${esc(c.current_signature)}</div>`
    : impact === "breaking" && !c.base_signature
      ? `<div class="review-sig-old">− ${esc(t(lang, "review.change_removed"))}</div>`
      : "";
  const callers = c.callers || [];
  const callersHtml = callers.length
    ? `<div class="review-callers"><span class="cleanup-subpath">${esc(t(lang, "review.callers_label"))}:</span>${callers.map((id) => `<button type="button" class="link-chip" data-jump="${esc(id)}">${esc(id)}</button>`).join("")}</div>`
    : "";
  const showChangeTag = !(impact === "added" && c.change === "added");
  const changeTagHtml = showChangeTag ? `<span class="tag">${esc(t(lang, changeKindKey(c.change)))}</span>` : "";
  return `<div class="review-card ${impact}">
    <div class="review-card-head">
      <span class="review-impact-badge ${impact}">${esc(t(lang, impactKey(impact)))}</span>
      ${changeTagHtml}
      ${ownerBtn}
    </div>
    <strong class="contract-name">${esc(contractLabel(c))}</strong>
    ${c.path ? `<div class="cleanup-subpath file-path">${esc(c.path)}</div>` : ""}
    ${oldSig || newSig ? `<div class="review-sig">${oldSig}${newSig}</div>` : ""}
    ${callersHtml}
  </div>`;
}

export function renderReviewPanel(panelEl, appState, handlers) {
  const lang = appState.lang || "sv";
  const { loading = false, error = null, available = true, baseRef = null, reasonCode = null, reason = null, report = null } =
    appState.reviewState || {};
  const displayedBase = appState.reviewBaseRef || report?.base_ref || baseRef || "main";
  const header = `<div class="panel-header">
    <div class="panel-kicker">${esc(t(lang, "review.kicker"))}</div>
    <div class="panel-title-row">
      <h2 class="panel-title">${esc(t(lang, "review.title"))}</h2>
      <div class="review-head-btns">
        <button id="btn-refresh-review" type="button" class="ghost-btn"${loading ? " disabled" : ""}>${esc(t(lang, "review.refresh"))}</button>
        <button id="btn-close-review" type="button">${esc(t(lang, "panel.back"))}</button>
      </div>
    </div>
    <p class="panel-summary">${esc(t(lang, "review.desc"))}</p>
    <div class="review-controls">
      <label class="review-base-label" for="review-base-input">${esc(t(lang, "review.base_label"))}</label>
      <input id="review-base-input" class="review-base-input" type="text" value="${esc(displayedBase)}" placeholder="${esc(t(lang, "review.base_ph"))}" />
      <button id="btn-review-apply-base" type="button" class="ghost-btn"${loading ? " disabled" : ""}>${esc(t(lang, "review.base_apply"))}</button>
    </div>
  </div>`;

  if (loading && !report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "review.loading"))}</p>`;
    return bindReviewChrome(panelEl, handlers);
  }
  if (error) {
    panelEl.innerHTML = `${header}<div class="finding-card red"><strong>${esc(t(lang, "review.unavailable_title"))}</strong><div class="cleanup-subpath">${esc(error)}</div></div>`;
    return bindReviewChrome(panelEl, handlers);
  }
  if (!available) {
    const desc = reasonCode === "preview_mode"
      ? t(lang, "review.unavailable_preview")
      : reasonCode === "no_git_repo"
        ? t(lang, "review.unavailable_no_git")
        : lang === "en"
          ? t(lang, "review.unavailable_error")
          : (reason || t(lang, "review.unavailable_error"));
    panelEl.innerHTML = `${header}<div class="finding-card yellow"><strong>${esc(t(lang, "review.unavailable_title"))}</strong><div class="cleanup-subpath">${esc(desc)}</div></div>`;
    return bindReviewChrome(panelEl, handlers);
  }
  if (!report) {
    panelEl.innerHTML = `${header}<p class="panel-summary">${esc(t(lang, "review.unavailable_error"))}</p>`;
    return bindReviewChrome(panelEl, handlers);
  }

  const verdict = normalizeVerdict(report.verdict);
  const counts = getReviewCounts(report);
  const isOk = verdict === "ok";
  const verdictCard = `<div class="review-verdict-card ${verdict}">
    <div class="review-verdict-head">
      <strong class="review-verdict-title">${esc(verdictGlyph(verdict))} ${esc(t(lang, `review.verdict_${verdict}`))}</strong>
      <span class="tag">${esc(t(lang, "review.against_base", { base: report.base_ref || displayedBase }))}</span>
    </div>
    ${renderSummaryChips(counts, lang) || `<div class="cleanup-subpath">${esc(t(lang, "review.clean_msg"))}</div>`}
  </div>
  <button id="btn-review-backlash" type="button" class="${isOk ? "ghost-btn" : "primary-btn"} review-backlash-btn">${esc(t(lang, isOk ? "review.backlash_ok_btn" : "review.backlash_btn"))}</button>`;

  const contracts = report.contract_changes || [];
  const contractsHtml = contracts.length
    ? contracts.map((c) => renderContractCard(c, lang)).join("")
    : `<p class="panel-summary">${esc(t(lang, "review.contracts_empty"))}</p>`;
  const findings = report.diff?.findings_added || [];
  const findingsSection = findings.length
    ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "review.findings_title", { n: findings.length }))}</h3>${findings
        .map((f) => {
          const jumpBtn = f.block_id ? `<button type="button" class="link-chip" data-jump="${esc(f.block_id)}">${esc(f.block_id)}</button> ` : "";
          const pathTag = f.path && f.path !== f.block_id ? `<span class="tag">${esc(f.path)}</span> ` : "";
          return `<div class="finding-card ${f.severity === "red" ? "red" : "yellow"}">${jumpBtn}${pathTag}<strong>${esc(findingIcon(f.rule))} ${esc(f.rule)}</strong>: ${esc(localizeFindingMsg(f.rule, f.message, lang))}</div>`;
        })
        .join("")}</div>`
    : "";
  const edges = report.diff?.edges_added || [];
  const edgesSection = edges.length
    ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "review.edges_title", { n: edges.length }))}</h3>${edges
        .map((e) => `<div class="review-card${e.has_violation ? " breaking is-violation" : ""}"><div class="review-card-head"><button type="button" class="link-chip" data-jump="${esc(e.from)}">${esc(e.from)}</button><span class="edge-arrow-sep">→</span><button type="button" class="link-chip" data-jump="${esc(e.to)}">${esc(e.to)}</button>${e.has_violation ? `<span class="review-impact-badge breaking">${esc(t(lang, "review.edge_violation"))}</span>` : ""}</div></div>`)
        .join("")}</div>`
    : "";
  const { untestedBlocks, tests } = extractTestInfo(report);
  const extraTests = Math.max(0, tests.length - 12);
  const moreTestsHtml = extraTests > 0
    ? `<div class="cleanup-subpath">${esc(t(lang, "review.tests_more", { n: extraTests }))}</div>`
    : "";
  const testsSection = untestedBlocks.length || tests.length
    ? `<div class="section-block"><h3 class="section-title">${esc(t(lang, "review.tests_title", { n: tests.length }))}</h3>${untestedBlocks.length ? `<div class="review-callers"><span class="cleanup-subpath">${esc(t(lang, "review.untested_label"))}:</span>${untestedBlocks.map((id) => `<button type="button" class="link-chip review-untested-chip" data-jump="${esc(id)}">${esc(id)} · ${esc(t(lang, "review.no_tests_short"))}</button>`).join("")}</div>` : ""}${tests.length ? `<div class="review-tests-list">${tests.slice(0, 12).map((tl) => `<div class="file-row"><span class="file-path" title="${esc(tl.path)}">${esc(tl.path)}</span>${tl.block_id ? `<button type="button" class="link-chip" data-jump="${esc(tl.block_id)}">${esc(tl.block_id)}</button>` : ""}</div>`).join("")}${moreTestsHtml}</div>` : ""}</div>`
    : "";

  panelEl.innerHTML = `${header}${verdictCard}<div class="section-block"><h3 class="section-title">${esc(t(lang, "review.contracts_title", { n: contracts.length }))}</h3>${contractsHtml}</div>${findingsSection}${edgesSection}${testsSection}`;
  bindReviewChrome(panelEl, handlers);
  panelEl.querySelector("#btn-review-backlash")?.addEventListener("click", () => {
    const prompt = buildReviewBacklashPrompt(report, lang);
    if (prompt) handlers.onCopyMission(prompt);
  });
}
