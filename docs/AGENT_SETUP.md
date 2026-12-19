# NordArch — Färdig AI-agentmall & 1-sekunds start (`AGENT_SETUP`)

Den här guiden visar hur du kopplar in NordArch från minut 1 i valfritt projekt (Python, Rust, C# eller TypeScript/JavaScript) så att alla AI-agenter använder den deterministiska arkitekturkartan i stället för att slösa tokens på att läsa hela kodbasen.

---

## 1. 1-sekunds uppstart i ett projekt

```powershell
# 0. Engångsinstallation av nordarch.exe på Windows PATH (körs från D:\Projects\NordArch)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install.ps1

# 1. Förhandsgranska komplett inkoppling (arch.json + AGENTS.md-block + hook, skriver 0 filer)
nordarch setup --lang sv

# 2. Skriv atomiskt och verifiera direkt
nordarch setup --write --lang sv
nordarch check --strict
```

*(För bara `docs/arch.json` utan hook/AGENTS.md-block finns även `nordarch init --write --lang sv`. För engelska: `--lang en`.)*

---

## 2. Färdig regeltext att klistra in i `AGENTS.md` (Svenska)

```markdown
## Arkitektur & Token-snål navigation (NordArch)
- Före ändring eller sökning i kodbasen: fråga `nordarch` i stället för att läsa många källfiler.
  - Snabb översikt: `nordarch overview`
  - 1-anrops uppdrags-brief (regler, grannkontrakt, lärdomar, tester, luckor & cirkelklipp): `nordarch brief <kloss|fil>`
  - Hitta kloss, symbol eller dokument: `nordarch find <ord>`
  - Granska ansvar, filer, tester, dokument & regler för en kloss: `nordarch focus <kloss>`
  - Hämta publika signaturer & radnummer för kloss eller fil: `nordarch api <kloss|fil>`
  - Hitta vem som använder en symbol (fil, radnummer, roll): `nordarch refs <symbol>`
  - Räkna sprängradie före gränssnittsändring: `nordarch impact <kloss>`
  - Pröva om import är tillåten före ny koppling: `nordarch path <A> <B>`
  - Förklara exakta filer och symboler bakom pilen A -> B: `nordarch why <A> <B>`
  - Samlad städkoll (oanvända filer, publika delar, utgående klossar): `nordarch cleanup`
  - Ändringshetta & dolda Git-kopplingar (skrivskyddat): `nordarch heat [--days 30|90]`
  - Undanta tredjeparts-/genererade sökvägar i `meta.exclude_paths`: `nordarch exclude add|remove <mönster>` *(primärt för importerad tredjepartskod eller genererade filer — **använd aldrig** för att dölja cirklar, radgränsbrott eller andra arkitekturfel i projektets egen kod).*
  - Visa flödesbudget eller kantfallsluckor: `nordarch flow [id]` / `nordarch matrix --gaps`
  - Jämför mot Git-baslinje & hälsotrend: `nordarch diff --base main --strict` / `nordarch trend --limit 6`
  - Lämna förslag till Morgonfacket (utan att mutera `docs/arch.json`): `nordarch proposal add ...` (t.ex. `learning <kloss> --rule "..."` eller `allow-dup <symbol>`)
  - Exportera Stadsplanen som fristående SVG: `nordarch export --format svg --out docs/stadsplan.svg`
- Läs alltid de faktiska filerna du ändrar före redigering — kontrakt och sammanfattningar ersätter inte källkod.
- Före leverans/commit: `nordarch check --strict` måste ge exit 0 (`0 red`). Se [NORTHIMPROVE_SUITE.md](NORTHIMPROVE_SUITE.md) för svitflöde i sandlåda/worktree.
```

---

## 3. Ready-to-paste rule for `AGENTS.md` (English)

```markdown
## Architecture & Low-Token Navigation (NordArch)
- Before reading multiple source files or adding dependencies, query `nordarch` first:
  - Compact map: `nordarch overview`
  - One-call AI briefing (rules, neighbor contracts, learnings, tests, gaps & cycle cuts): `nordarch brief <block|file>`
  - Find block, symbol or doc: `nordarch find <query>`
  - Inspect files, tests, docs and rules for a block: `nordarch focus <block>`
  - Inspect public signatures & line numbers for a block or file: `nordarch api <block|file>`
  - Find cross-file references & callers for a symbol: `nordarch refs <symbol>`
  - Check blast radius before API changes: `nordarch impact <block>`
  - Verify whether A may import B: `nordarch path <A> <B>`
  - Explain exact files and symbols behind edge A -> B: `nordarch why <A> <B>`
  - Combined cleanup hints (unused files/symbols, deprecated blocks): `nordarch cleanup`
  - Change heat & hidden Git couplings (read-only): `nordarch heat [--days 30|90]`
  - Exclude third-party/generated paths in `meta.exclude_paths`: `nordarch exclude add|remove <pattern>` *(primarily for imported third-party code or generated files — **never** use it to hide cycles, line-limit violations, or other architecture issues in your own code).*
  - Inspect flow budgets or matrix gaps: `nordarch flow [id]` / `nordarch matrix --gaps`
  - Compare against Git base & health trend: `nordarch diff --base main --strict` / `nordarch trend --limit 6`
  - Submit proposals to Morning Inbox (without mutating `docs/arch.json`): `nordarch proposal add ...` (e.g. `learning <block> --rule "..."` or `allow-dup <symbol>`)
  - Export standalone City Plan SVG: `nordarch export --format svg --out docs/city_plan.svg`
- Always read the actual files you modify before editing — contracts and summaries do not replace source code.
- Before finishing any change, run `nordarch check --strict` (must exit 0). See [NORTHIMPROVE_SUITE.md](NORTHIMPROVE_SUITE.md) for decoupled suite workflows.
```

---

## 4. Kvalitetshook / release-gate (1 rad)

Lägg in denna rad i projektets stopp-hook eller release-skript:

```powershell
& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw "Arkitekturkontroll misslyckades!" }
```
