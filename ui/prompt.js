export function defaultIntentForBlock(block) {
  if (!block) return "Granska ansvar och beroenden innan ändring.";
  const firstRed = (block.findings || []).find((f) => f.severity === "red");
  if (firstRed) {
    return `Åtgärda ${firstRed.rule}: ${firstRed.message}`;
  }
  const firstWarn = (block.findings || []).find((f) => f.severity === "yellow");
  if (firstWarn) {
    return `Förebygg tak eller drift: ${firstWarn.message}`;
  }
  return `Utöka eller refaktorera ${block.id} med bibehållen ren arkitektur.`;
}

export function estimateTokens(text) {
  if (!text) return 0;
  const words = text.trim().split(/\s+/).filter(Boolean).length;
  return Math.max(words, Math.ceil(text.length / 4));
}

export function buildAiMissionPrompt(model, selectedIds, customIntent) {
  const blocksById = new Map((model?.blocks || []).map((b) => [b.id, b]));
  const chosen = (selectedIds || [])
    .map((id) => blocksById.get(id))
    .filter(Boolean)
    .slice(0, 3);

  if (chosen.length === 0) {
    return "";
  }

  const primary = chosen[0];
  const intent = (customIntent || "").trim() || defaultIntentForBlock(primary);
  const maxLines = model?.max_file_lines || 600;

  const targetLine = chosen
    .map((b) => {
      const facadePart = b.facade ? `, fasad: ${b.facade}` : "";
      return `${b.id} (zon: ${b.zone}${facadePart}, max ${maxLines} rader)`;
    })
    .join(" | ");

  const ruleParts = [];
  if (primary.facade) {
    ruleParts.push(`Behåll fasaden ${primary.facade}`);
  }
  if (primary.files && primary.files.length > 0) {
    ruleParts.push(`nya hjälpfiler ska följa ${primary.id}:s sökvägsmönster`);
  } else {
    ruleParts.push("lägg bara filer som matchar klossens paths i docs/arch.json");
  }
  const rulesText = ruleParts.join("; ") + ".";

  const forbidSet = new Set();
  for (const b of chosen) {
    if (b.forbid_summary) {
      forbidSet.add(b.forbid_summary);
    }
  }
  const forbidText = Array.from(forbidSet).join(" ") || "Inga cirklar eller otillåtna zonberoenden.";

  const focusCmd = `nordarch focus ${primary.id}`;
  return [
    `UPPDRAG (NordArch): ${intent}`,
    `MÅLKLOSS: ${targetLine}`,
    `REGLER: ${rulesText}`,
    `FÖRBJUDET: ${forbidText}`,
    `KONTROLL: Kör \`${focusCmd}\` före ändring och \`nordarch check --strict\` efteråt.`,
  ].join("\n");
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
