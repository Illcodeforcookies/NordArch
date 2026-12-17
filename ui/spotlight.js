import { t } from "./i18n.js";

export function searchModel(model, lang, query) {
  const q = query.trim().toLowerCase();
  if (!model) return [];
  const results = [];
  for (const b of model.blocks) {
    let score = 0;
    let hint = b.zone;
    if (!q) {
      score = b.health === "red" ? 90 : b.health === "yellow" ? 70 : 50;
    } else {
      const idLow = b.id.toLowerCase();
      if (idLow === q) score = 100;
      else if (idLow.startsWith(q)) score = 90;
      else if (idLow.includes(q)) score = 75;
      else if (b.summary.toLowerCase().includes(q)) score = 60;
      else if ((b.symbols || []).some((s) => s.toLowerCase().includes(q))) {
        score = 80;
        hint = t(lang, "spotlight.hint.sym", { zone: b.zone });
      } else if ((b.files || []).some((f) => f.path.toLowerCase().includes(q))) {
        score = 72;
        hint = t(lang, "spotlight.hint.file", { zone: b.zone });
      } else if ((b.tags || []).some((tg) => tg.toLowerCase().includes(q))) {
        score = 65;
        hint = t(lang, "spotlight.hint.tag", { zone: b.zone });
      }
    }
    if (score > 0) {
      results.push({ kind: "block", id: b.id, title: b.id, hint, health: b.health, score });
    }
  }
  for (const d of model.docs || []) {
    let score = 0;
    if (!q) {
      score = 40;
    } else {
      const idLow = d.id.toLowerCase();
      const titleLow = d.title.toLowerCase();
      if (idLow === q || titleLow === q) score = 96;
      else if (titleLow.startsWith(q) || idLow.startsWith(q)) score = 88;
      else if (titleLow.includes(q) || idLow.includes(q) || d.path.toLowerCase().includes(q)) score = 76;
      else if ((d.headings || []).some((h) => h.toLowerCase().includes(q))) score = 74;
      else if (d.summary.toLowerCase().includes(q)) score = 62;
      else if ((d.tags || []).some((tg) => tg.toLowerCase().includes(q))) score = 58;
    }
    if (score > 0) {
      results.push({
        kind: "doc",
        id: d.id,
        title: d.title,
        hint: t(lang, "spotlight.hint.doc", { path: d.path }),
        score,
      });
    }
  }
  results.sort((a, b) => b.score - a.score || a.id.localeCompare(b.id));
  return results.slice(0, 12);
}

export function createSpotlight({ backdrop, input, meta, results, getModel, getLang, onChoose }) {
  let matches = [];
  let index = 0;

  function renderList() {
    const t0 = performance.now();
    matches = searchModel(getModel(), getLang(), input.value);
    const ms = (performance.now() - t0).toFixed(2);
    if (index >= matches.length) index = 0;
    meta.textContent = t(getLang(), "spotlight.meta", { count: matches.length, ms });
    results.innerHTML = "";
    matches.forEach((item, idx) => {
      const li = document.createElement("li");
      li.className = `spotlight-item${idx === index ? " active" : ""}`;
      li.setAttribute("role", "option");
      const left = document.createElement("strong");
      left.textContent = item.title;
      const right = document.createElement("span");
      right.className = "panel-summary";
      right.textContent = item.hint;
      li.append(left, right);
      li.addEventListener("click", () => {
        close();
        onChoose(item);
      });
      results.appendChild(li);
    });
  }

  function open() {
    backdrop.classList.remove("hidden");
    input.value = "";
    index = 0;
    renderList();
    input.focus();
  }

  function close() {
    backdrop.classList.add("hidden");
  }

  function isOpen() {
    return !backdrop.classList.contains("hidden");
  }

  backdrop.addEventListener("click", (ev) => {
    if (ev.target === backdrop) close();
  });
  input.addEventListener("input", () => {
    index = 0;
    renderList();
  });
  input.addEventListener("keydown", (ev) => {
    if (ev.key === "ArrowDown") {
      ev.preventDefault();
      if (matches.length > 0) {
        index = (index + 1) % matches.length;
        renderList();
      }
    } else if (ev.key === "ArrowUp") {
      ev.preventDefault();
      if (matches.length > 0) {
        index = (index - 1 + matches.length) % matches.length;
        renderList();
      }
    } else if (ev.key === "Enter") {
      ev.preventDefault();
      const chosen = matches[index];
      if (chosen) {
        close();
        onChoose(chosen);
      }
    } else if (ev.key === "Escape") {
      ev.preventDefault();
      close();
    }
  });

  return { open, close, isOpen };
}
