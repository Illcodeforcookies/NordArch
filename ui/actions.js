import { esc, t } from "./i18n.js";

async function postJson(url, payload) {
  const res = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const text = await res.text();
  let data = {};
  try {
    data = text ? JSON.parse(text) : {};
  } catch {
    data = { error: text };
  }
  if (!res.ok) {
    throw new Error(data.error || `HTTP ${res.status}`);
  }
  return data;
}

export function createActionController({ backdrop, modal, getModel, getLang, onMutated, showToast }) {
  function isOpen() {
    return Boolean(backdrop && !backdrop.classList.contains("hidden"));
  }

  function close() {
    if (!backdrop || !modal) return;
    backdrop.classList.add("hidden");
    modal.innerHTML = "";
  }

  function guardWritable() {
    const model = getModel();
    if (!model) return false;
    if (model.read_only) {
      showToast(t(getLang(), "action.readonly_toast"));
      return false;
    }
    return true;
  }

  function showFormError(msg) {
    const errEl = modal?.querySelector("#action-form-error");
    if (!errEl) return;
    errEl.textContent = msg;
    errEl.classList.toggle("hidden", !msg);
  }

  function openNewBlockModal(defaultZoneId) {
    if (!guardWritable() || !backdrop || !modal) return;
    const model = getModel();
    const lang = getLang();
    const zones = model.zones || [];
    const selectedZone = defaultZoneId && zones.some((z) => z.id === defaultZoneId)
      ? defaultZoneId
      : (zones[0]?.id || "");
    const zoneOpts = zones
      .map((z) => `<option value="${esc(z.id)}"${z.id === selectedZone ? " selected" : ""}>${esc(z.name)} (${esc(z.id)})</option>`)
      .join("");

    modal.innerHTML = `
      <form id="action-form" class="action-form">
        <div class="action-head">
          <h3>${esc(t(lang, "modal.block.title"))}</h3>
          <button id="btn-modal-close" type="button" class="ghost-btn">✕</button>
        </div>
        <div class="form-grid">
          <label class="form-field">
            <span>${esc(t(lang, "modal.block.id"))}</span>
            <input id="f-block-id" type="text" required placeholder="${esc(t(lang, "modal.block.id_ph"))}" />
          </label>
          <label class="form-field">
            <span>${esc(t(lang, "modal.block.zone"))}</span>
            <select id="f-block-zone">${zoneOpts}</select>
          </label>
          <label class="form-field">
            <span>${esc(t(lang, "modal.block.status"))}</span>
            <select id="f-block-status">
              <option value="planned" selected>${esc(t(lang, "status.planned"))}</option>
              <option value="active">${esc(t(lang, "modal.status.active"))}</option>
              <option value="deprecated">${esc(t(lang, "modal.status.deprecated"))}</option>
            </select>
          </label>
          <label class="form-field">
            <span>${esc(t(lang, "modal.block.tags"))}</span>
            <input id="f-block-tags" type="text" placeholder="${esc(t(lang, "modal.block.tags_ph"))}" />
          </label>
        </div>
        <label class="form-field">
          <span>${esc(t(lang, "modal.block.summary"))}</span>
          <input id="f-block-summary" type="text" required placeholder="${esc(t(lang, "modal.block.summary_ph"))}" />
        </label>
        <div class="form-grid">
          <label class="form-field">
            <span>${esc(t(lang, "modal.block.paths"))}</span>
            <input id="f-block-paths" type="text" placeholder="${esc(t(lang, "modal.block.paths_ph"))}" />
          </label>
          <label class="form-field">
            <span>${esc(t(lang, "modal.block.facade"))}</span>
            <input id="f-block-facade" type="text" placeholder="${esc(t(lang, "modal.block.facade_ph"))}" />
          </label>
        </div>
        <div id="action-form-error" class="finding-card red hidden"></div>
        <div class="action-foot">
          <button id="btn-modal-cancel" type="button">${esc(t(lang, "modal.cancel"))}</button>
          <button id="btn-modal-submit" type="submit" class="primary-btn">${esc(t(lang, "modal.block.save"))}</button>
        </div>
      </form>
    `;

    backdrop.classList.remove("hidden");
    modal.querySelector("#f-block-id")?.focus();
    modal.querySelector("#btn-modal-close")?.addEventListener("click", close);
    modal.querySelector("#btn-modal-cancel")?.addEventListener("click", close);
    modal.querySelector("#action-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      showFormError("");
      const splitCsv = (raw) => raw.split(",").map((s) => s.trim()).filter(Boolean);
      const payload = {
        id: modal.querySelector("#f-block-id").value.trim(),
        zone: modal.querySelector("#f-block-zone").value,
        status: modal.querySelector("#f-block-status").value,
        summary: modal.querySelector("#f-block-summary").value.trim(),
        paths: splitCsv(modal.querySelector("#f-block-paths").value),
        tags: splitCsv(modal.querySelector("#f-block-tags").value),
        facade: modal.querySelector("#f-block-facade").value.trim() || null,
        symbols: [],
      };
      try {
        const res = await postJson("/api/block", payload);
        close();
        showToast(t(getLang(), "action.block_saved", { id: res.target }));
        await onMutated({ selectBlockId: payload.id });
      } catch (err) {
        showFormError(err.message);
      }
    });
  }

  function openNewMatrixModal(defaultOwnerId, preset = null) {
    if (!guardWritable() || !backdrop || !modal) return;
    const model = getModel();
    const lang = getLang();
    const matrices = model.matrices || [];
    const blocks = model.blocks || [];
    const chosenOwner = preset?.owner || defaultOwnerId;
    const ownerId = chosenOwner && blocks.some((b) => b.id === chosenOwner)
      ? chosenOwner
      : (blocks[0]?.id || "");

    const matrixOpts = [
      ...matrices.map((m) => `<option value="${esc(m.id)}"${preset?.matrixId === m.id ? " selected" : ""}>${esc(m.name)} (${esc(m.id)})</option>`),
      `<option value="__new__">${esc(t(lang, "modal.matrix.new_option"))}</option>`,
    ].join("");
    const ownerOpts = blocks
      .map((b) => `<option value="${esc(b.id)}"${b.id === ownerId ? " selected" : ""}>${esc(b.id)} (${esc(b.zone)})</option>`)
      .join("");

    modal.innerHTML = `
      <form id="action-form" class="action-form">
        <div class="action-head">
          <h3>${esc(t(lang, "modal.matrix.title"))}</h3>
          <button id="btn-modal-close" type="button" class="ghost-btn">✕</button>
        </div>
        <div class="form-grid">
          <label class="form-field">
            <span>${esc(t(lang, "modal.matrix.select"))}</span>
            <select id="f-matrix-select">${matrixOpts}</select>
          </label>
          <label class="form-field">
            <span>${esc(t(lang, "modal.matrix.owner"))}</span>
            <select id="f-matrix-owner">${ownerOpts}</select>
          </label>
        </div>
        <div id="new-matrix-fields" class="form-grid ${matrices.length === 0 ? "" : "hidden"}">
          <label class="form-field">
            <span>${esc(t(lang, "modal.matrix.new_id"))}</span>
            <input id="f-matrix-new-id" type="text" placeholder="${esc(t(lang, "modal.matrix.new_id_ph"))}" />
          </label>
          <label class="form-field">
            <span>${esc(t(lang, "modal.matrix.new_name"))}</span>
            <input id="f-matrix-new-name" type="text" placeholder="${esc(t(lang, "modal.matrix.new_name_ph"))}" />
          </label>
        </div>
        <div class="form-grid">
          <label class="form-field">
            <span>${esc(t(lang, "modal.matrix.row"))}</span>
            <select id="f-matrix-row"></select>
            <input id="f-matrix-row-new" type="text" class="hidden" placeholder="${esc(t(lang, "modal.matrix.row_ph"))}" />
          </label>
          <label class="form-field">
            <span>${esc(t(lang, "modal.matrix.col"))}</span>
            <select id="f-matrix-col"></select>
            <input id="f-matrix-col-new" type="text" class="hidden" placeholder="${esc(t(lang, "modal.matrix.col_ph"))}" />
          </label>
        </div>
        <label class="form-field">
          <span>${esc(t(lang, "modal.matrix.expect"))}</span>
          <input id="f-matrix-expect" type="text" required value="${esc(preset?.expect || "")}" placeholder="${esc(t(lang, "modal.matrix.expect_ph"))}" />
        </label>
        <label class="form-field">
          <span>${esc(t(lang, "modal.matrix.test"))}</span>
          <input id="f-matrix-test" type="text" value="${esc(preset?.test || "")}" placeholder="${esc(t(lang, "modal.matrix.test_ph"))}" />
        </label>
        <div id="action-form-error" class="finding-card red hidden"></div>
        <div class="action-foot">
          <button id="btn-modal-cancel" type="button">${esc(t(lang, "modal.cancel"))}</button>
          <button id="btn-modal-submit" type="submit" class="primary-btn">${esc(t(lang, "modal.matrix.save"))}</button>
        </div>
      </form>
    `;

    const selMatrix = modal.querySelector("#f-matrix-select");
    const newMatFields = modal.querySelector("#new-matrix-fields");
    const selRow = modal.querySelector("#f-matrix-row");
    const inpRowNew = modal.querySelector("#f-matrix-row-new");
    const selCol = modal.querySelector("#f-matrix-col");
    const inpColNew = modal.querySelector("#f-matrix-col-new");

    function syncAxisInputs() {
      const mId = selMatrix.value;
      newMatFields.classList.toggle("hidden", mId !== "__new__");
      const mObj = matrices.find((m) => m.id === mId);
      const rows = mObj?.rows || [];
      const cols = mObj?.cols || [];
      selRow.innerHTML = [
        ...rows.map((r, i) => `<option value="${i}">${esc(r)}</option>`),
        `<option value="new">${esc(t(lang, "modal.matrix.new_row"))}</option>`,
      ].join("");
      selCol.innerHTML = [
        ...cols.map((c, i) => `<option value="${i}">${esc(c)}</option>`),
        `<option value="new">${esc(t(lang, "modal.matrix.new_col"))}</option>`,
      ].join("");
      if (rows.length === 0) selRow.value = "new";
      if (cols.length === 0) selCol.value = "new";
      if (preset && mId === preset.matrixId) {
        if (preset.rowIdx !== undefined && rows[Number(preset.rowIdx)] !== undefined) selRow.value = String(preset.rowIdx);
        if (preset.colIdx !== undefined && cols[Number(preset.colIdx)] !== undefined) selCol.value = String(preset.colIdx);
      }
      inpRowNew.classList.toggle("hidden", selRow.value !== "new");
      inpColNew.classList.toggle("hidden", selCol.value !== "new");
    }

    selMatrix.addEventListener("change", syncAxisInputs);
    selRow.addEventListener("change", () => inpRowNew.classList.toggle("hidden", selRow.value !== "new"));
    selCol.addEventListener("change", () => inpColNew.classList.toggle("hidden", selCol.value !== "new"));
    syncAxisInputs();

    backdrop.classList.remove("hidden");
    modal.querySelector("#f-matrix-expect")?.focus();
    modal.querySelector("#btn-modal-close")?.addEventListener("click", close);
    modal.querySelector("#btn-modal-cancel")?.addEventListener("click", close);
    modal.querySelector("#action-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      showFormError("");
      const isNewMat = selMatrix.value === "__new__";
      const matrixId = isNewMat ? modal.querySelector("#f-matrix-new-id").value.trim() : selMatrix.value;
      const matrixName = isNewMat ? modal.querySelector("#f-matrix-new-name").value.trim() : null;
      const rowTok = selRow.value;
      const colTok = selCol.value;
      const payload = {
        matrix: matrixId,
        name: matrixName || null,
        cell: `${rowTok}:${colTok}`,
        row: rowTok === "new" ? inpRowNew.value.trim() : null,
        col: colTok === "new" ? inpColNew.value.trim() : null,
        expect: modal.querySelector("#f-matrix-expect").value.trim(),
        owner: modal.querySelector("#f-matrix-owner").value,
        test: modal.querySelector("#f-matrix-test").value.trim() || null,
      };
      try {
        await postJson("/api/matrix", payload);
        close();
        showToast(t(getLang(), "action.matrix_saved", { matrix: matrixId }));
        await onMutated({ selectBlockId: payload.owner });
      } catch (err) {
        showFormError(err.message);
      }
    });
  }

  async function approveDriftFile(path, block) {
    if (!guardWritable()) return;
    try {
      await postJson("/api/drift/approve", { path, block });
      showToast(t(getLang(), "action.drift_approved", { target: path, block }));
      await onMutated({});
    } catch (err) {
      showToast(err.message);
    }
  }

  async function rejectDriftFile(path) {
    if (!guardWritable()) return;
    try {
      await postJson("/api/drift/reject", { path });
      showToast(t(getLang(), "action.drift_rejected", { target: path }));
      await onMutated({});
    } catch (err) {
      showToast(err.message);
    }
  }

  async function approveProposal(proposalId) {
    if (!guardWritable()) return;
    try {
      await postJson("/api/drift/approve", { proposal_id: proposalId });
      showToast(t(getLang(), "action.prop_approved", { id: proposalId }));
      await onMutated({});
    } catch (err) {
      showToast(err.message);
    }
  }

  async function rejectProposal(proposalId) {
    if (!guardWritable()) return;
    try {
      await postJson("/api/drift/reject", { proposal_id: proposalId });
      showToast(t(getLang(), "action.prop_rejected", { id: proposalId }));
      await onMutated({});
    } catch (err) {
      showToast(err.message);
    }
  }

  async function setIgnoredCycle(cycle, restore) {
    if (!guardWritable()) return;
    try {
      await postJson("/api/cycle/ignore", { cycle, restore });
      showToast(t(getLang(), restore ? "cycle.restored_toast" : "cycle.ignored_toast"));
      await onMutated({});
    } catch (err) {
      showToast(err.message);
    }
  }

  async function setAllowUnused(key, restore) {
    if (!guardWritable()) return;
    try {
      await postJson("/api/cleanup/allow", { key, restore });
      showToast(t(getLang(), restore ? "cleanup.restored_toast" : "cleanup.allowed_toast"));
      await onMutated({});
    } catch (err) {
      showToast(err.message);
    }
  }

  async function setExcludePath(rawPattern, remove) {
    if (!guardWritable()) return { ok: false };
    const pattern = String(rawPattern || "").trim();
    if (!pattern) return { ok: false };
    try {
      await postJson("/api/exclude", { pattern, remove });
      showToast(t(getLang(), remove ? "exclude.removed_toast" : "exclude.added_toast", { pattern }));
      await onMutated({});
      return { ok: true };
    } catch (err) {
      showToast(err.message);
      return { ok: false, error: err.message };
    }
  }

  backdrop?.addEventListener("click", (ev) => {
    if (ev.target === backdrop) close();
  });

  return {
    isOpen,
    close,
    openNewBlockModal,
    openNewMatrixModal,
    approveDriftFile,
    rejectDriftFile,
    approveProposal,
    rejectProposal,
    ignoreCycle: (cycle) => setIgnoredCycle(cycle, false),
    restoreCycle: (cycle) => setIgnoredCycle(cycle, true),
    allowUnused: (key) => setAllowUnused(key, false),
    restoreUnused: (key) => setAllowUnused(key, true),
    addExcludePath: (pattern) => setExcludePath(pattern, false),
    removeExcludePath: (pattern) => setExcludePath(pattern, true),
  };
}
