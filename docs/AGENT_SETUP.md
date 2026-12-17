# NordArch — Färdig AI-agentmall & 1-sekunds start (`AGENT_SETUP`)

Den här guiden visar hur du kopplar in NordArch från minut 1 i valfritt projekt (Python, Rust, C# eller TypeScript/JavaScript) så att alla AI-agenter använder den deterministiska arkitekturkartan i stället för att slösa tokens på att läsa hela kodbasen.

---

## 1. 1-sekunds uppstart i ett projekt

```powershell
# 1. Förhandsgranska föreslagen karta (skriver 0 filer)
nordarch init --lang sv

# 2. Skriv docs/arch.json atomiskt
nordarch init --write --lang sv

# 3. Kontrollera direkt efteråt
nordarch check --strict
```

*(För engelska kommandon och beskrivningar, använd `--lang en`.)*

---

## 2. Färdig regeltext att klistra in i `AGENTS.md` (Svenska)

```markdown
## Arkitektur & Token-snål navigation (NordArch)
- Före ändring eller sökning i kodbasen: fråga `nordarch` i stället för att läsa många källfiler.
  - Snabb översikt: `nordarch overview`
  - Hitta kloss, symbol eller dokument: `nordarch find <ord>`
  - Granska ansvar, filer, dokument & regler för en kloss: `nordarch focus <kloss>`
  - Hämta publika signaturer & radnummer för kloss eller fil: `nordarch api <kloss|fil>`
  - Hitta vem som använder en symbol (fil, radnummer, roll): `nordarch refs <symbol>`
  - Räkna sprängradie före gränssnittsändring: `nordarch impact <kloss>`
  - Pröva om import är tillåten före ny koppling: `nordarch path <A> <B>`
  - Visa flödesbudget eller kantfallsluckor: `nordarch flow [id]` / `nordarch matrix --gaps`
  - Jämför mot Git-baslinje inför merge: `nordarch diff --base main --strict`
- Läs alltid de faktiska filerna du ändrar före redigering — kontrakt och sammanfattningar ersätter inte källkod.
- Före leverans/commit: `nordarch check --strict` måste ge exit 0 (`0 red`). Se [NORTHIMPROVE_SUITE.md](NORTHIMPROVE_SUITE.md) för svitflöde i sandlåda/worktree.
```

---

## 3. Ready-to-paste rule for `AGENTS.md` (English)

```markdown
## Architecture & Low-Token Navigation (NordArch)
- Before reading multiple source files or adding dependencies, query `nordarch` first:
  - Compact map: `nordarch overview`
  - Find block, symbol or doc: `nordarch find <query>`
  - Inspect files, docs and rules for a block: `nordarch focus <block>`
  - Inspect public signatures & line numbers for a block or file: `nordarch api <block|file>`
  - Find cross-file references & callers for a symbol: `nordarch refs <symbol>`
  - Check blast radius before API changes: `nordarch impact <block>`
  - Verify whether A may import B: `nordarch path <A> <B>`
  - Inspect flow budgets or matrix gaps: `nordarch flow [id]` / `nordarch matrix --gaps`
  - Compare changes against Git base before merge: `nordarch diff --base main --strict`
- Always read the actual files you modify before editing — contracts and summaries do not replace source code.
- Before finishing any change, run `nordarch check --strict` (must exit 0). See [NORTHIMPROVE_SUITE.md](NORTHIMPROVE_SUITE.md) for decoupled suite workflows.
```

---

## 4. Kvalitetshook / release-gate (1 rad)

Lägg in denna rad i projektets stopp-hook eller release-skript:

```powershell
& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw "Arkitekturkontroll misslyckades!" }
```
