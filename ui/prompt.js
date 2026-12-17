import { localizeFindingMsg } from "./i18n.js";

export function defaultIntentForBlock(block, lang = "sv") {
  const isEn = lang === "en";
  if (!block) {
    return isEn
      ? "Review responsibilities and dependencies before changing."
      : "Granska ansvar och beroenden innan ändring.";
  }
  const firstRed = (block.findings || []).find((f) => f.severity === "red");
  if (firstRed) {
    const msg = localizeFindingMsg(firstRed.rule, firstRed.message, lang);
    return isEn ? `Fix ${firstRed.rule}: ${msg}` : `Åtgärda ${firstRed.rule}: ${msg}`;
  }
  const firstWarn = (block.findings || []).find((f) => f.severity === "yellow");
  if (firstWarn) {
    const msg = localizeFindingMsg(firstWarn.rule, firstWarn.message, lang);
    return isEn ? `Prevent limit or drift: ${msg}` : `Förebygg tak eller drift: ${msg}`;
  }
  return isEn
    ? `Extend or refactor ${block.id} while keeping clean architecture.`
    : `Utöka eller refaktorera ${block.id} med bibehållen ren arkitektur.`;
}

export function estimateTokens(text) {
  if (!text) return 0;
  const words = text.trim().split(/\s+/).filter(Boolean).length;
  return Math.max(words, Math.ceil(text.length / 4));
}

export function buildAiMissionPrompt(model, selectedIds, customIntent, lang = "sv") {
  const isEn = lang === "en";
  const blocksById = new Map((model?.blocks || []).map((b) => [b.id, b]));
  const chosen = (selectedIds || [])
    .map((id) => blocksById.get(id))
    .filter(Boolean)
    .slice(0, 3);

  if (chosen.length === 0) {
    return "";
  }

  const primary = chosen[0];
  const intent = (customIntent || "").trim() || defaultIntentForBlock(primary, lang);
  const maxLines = model?.max_file_lines || 600;

  const targetLine = chosen
    .map((b) => {
      if (isEn) {
        const facadePart = b.facade ? `, facade: ${b.facade}` : "";
        return `${b.id} (zone: ${b.zone}${facadePart}, max ${maxLines} lines)`;
      }
      const facadePart = b.facade ? `, fasad: ${b.facade}` : "";
      return `${b.id} (zon: ${b.zone}${facadePart}, max ${maxLines} rader)`;
    })
    .join(" | ");

  const ruleParts = [];
  if (primary.facade) {
    ruleParts.push(isEn ? `Keep facade ${primary.facade}` : `Behåll fasaden ${primary.facade}`);
  }
  if (primary.files && primary.files.length > 0) {
    ruleParts.push(
      isEn
        ? `new helper files must match ${primary.id}'s path pattern`
        : `nya hjälpfiler ska följa ${primary.id}:s sökvägsmönster`
    );
  } else {
    ruleParts.push(
      isEn
        ? "only add files matching the block's paths in docs/arch.json"
        : "lägg bara filer som matchar klossens paths i docs/arch.json"
    );
  }
  const rulesText = ruleParts.join("; ") + ".";

  const forbidSet = new Set();
  for (const b of chosen) {
    const summary = isEn ? (b.forbid_summary_en || b.forbid_summary) : b.forbid_summary;
    if (summary) forbidSet.add(summary);
  }
  const forbidText =
    Array.from(forbidSet).join(" ") ||
    (isEn ? "No cycles or forbidden zone dependencies." : "Inga cirklar eller otillåtna zonberoenden.");

  const chosenIdSet = new Set(chosen.map((b) => b.id));
  const linkedDocs = (model?.docs || []).filter((d) =>
    (d.blocks || []).some((bid) => chosenIdSet.has(bid))
  );

  const focusCmd = `nordarch focus ${primary.id}`;
  const lines = isEn
    ? [
        `MISSION (NordArch): ${intent}`,
        `TARGET BLOCK: ${targetLine}`,
        `RULES: ${rulesText}`,
        `FORBIDDEN: ${forbidText}`,
      ]
    : [
        `UPPDRAG (NordArch): ${intent}`,
        `MÅLKLOSS: ${targetLine}`,
        `REGLER: ${rulesText}`,
        `FÖRBJUDET: ${forbidText}`,
      ];

  if (linkedDocs.length > 0) {
    const docList = linkedDocs.map((d) => `${d.id} (${d.path})`).join(", ");
    lines.push(isEn ? `DOCS: ${docList}` : `DOKUMENT: ${docList}`);
  }

  lines.push(
    isEn
      ? `CHECK: Run \`${focusCmd}\` before editing and \`nordarch check --strict\` afterwards.`
      : `KONTROLL: Kör \`${focusCmd}\` före ändring och \`nordarch check --strict\` efteråt.`
  );
  return lines.join("\n");
}

export async function copyTextToClipboard(text) {
  if (!text) return false;
  if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (err) {
      console.warn("Clipboard API nekad, använder textarea-fallback:", err);
    }
  }
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.position = "fixed";
  area.style.left = "-9999px";
  document.body.appendChild(area);
  area.select();
  let ok = false;
  try {
    ok = document.execCommand("copy");
  } catch (err) {
    console.warn("execCommand('copy') misslyckades:", err);
    ok = false;
  }
  document.body.removeChild(area);
  return ok;
}
