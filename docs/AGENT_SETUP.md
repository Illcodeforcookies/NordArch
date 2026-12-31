# NordArch — Färdig AI-agentmall & 1-sekunds start (`AGENT_SETUP`)

Den här guiden visar hur du kopplar in NordArch från minut 1 i valfritt projekt (Python, Rust, C#, TypeScript/JavaScript eller SQL) så att alla AI-agenter använder den deterministiska arkitekturkartan i stället för att slösa tokens på att läsa hela kodbasen.

---

## 1. 1-sekunds uppstart i ett projekt

```powershell
# 0. Engångsinstallation på Windows (välj ett alternativ):
#    - Kör NordArch-Setup-2.0.0-x64.exe (eller portabel .zip + install-portable.ps1)
#    - Eller från källkod: cargo install --path .  (alt. scripts/install.ps1)

# 1. Förhandsgranska komplett inkoppling (arch.json + AGENTS.md-block + hook, skriver 0 filer)
nordarch setup --lang sv

# 2. Skriv atomiskt och verifiera direkt
nordarch setup --write --hooks --lang sv
nordarch check --strict
```

*(För bara `docs/arch.json` utan hook/AGENTS.md-block finns även `nordarch init --write --lang sv`. För engelska: `--lang en`.)*

| Verktyg / Tool | Fil att placera regeltexten i | Rekommenderad gate |
| :--- | :--- | :--- |
| **Claude Code** | `CLAUDE.md` (eller `@AGENTS.md`) | Stopp-hook / Bash-hook: `check --strict` + `review --base main --strict` |
| **Cursor** | `AGENTS.md` eller `.cursor/rules/nordarch.mdc` | Pre-commit / task: `check --strict` + `review --strict` |
| **Antigravity / Codex / Windsurf** | `AGENTS.md` | Stopp-hook / pre-commit: `check --strict` + `review --strict` |
| **GitHub Copilot** | `.github/copilot-instructions.md` | GitHub Actions PR-gate (`exit 0/1`) |
| **CI / Git-hooks** | `AGENTS.md` + `docs/arch.json` | `pre-commit` + CI-jobb |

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
  - Riskradar — prioritera var nästa insats gör störst nytta: `nordarch hotspots [--days 30|90]`
  - Sök implicita tillstånd (globalt minne, klocka/slump/miljö, valfritt `--kind flags`): `nordarch state [--pure]` *(slå valfritt på `"forbid_pure_implicit_state": true` under `rules` i `docs/arch.json` för automatisk vakt i `"pure"`-klossar)*
  - Leverans- & kontraktsvakt mot Git-baslinje: `nordarch review --base main [--strict]`
  - Skrivvakt mot kända dubbelbyggen (`canonical_blocks`): `nordarch guard --changed` (eller `--file <fil> --stdin` / `--hook-stdin`, `exit 2` vid nytt brott; nivåer: `block`, `ratchet`, `warn`)
  - Automatisk dubblettdetektering (Lager 1, struktur + namn/signatur/anrop): `nordarch dupes [--file <fil>] [--base main] [--zone <id>] [--threshold 0.85] [--strict] [--json]` (undantag: `nordarch dupes allow|restore <nyckel>`)
  - Undanta tredjeparts-/genererade sökvägar i `meta.exclude_paths`: `nordarch exclude add|remove <mönster>` *(primärt för importerad tredjepartskod eller genererade filer — **använd aldrig** för att dölja cirklar, radgränsbrott eller andra arkitekturfel i projektets egen kod).*
  - Visa flödesbudget eller kantfallsluckor: `nordarch flow [id]` / `nordarch matrix --gaps`
  - Jämför mot Git-baslinje & hälsotrend: `nordarch diff --base main --strict` / `nordarch trend --limit 6`
  - Lämna förslag till Morgonfacket (utan att mutera `docs/arch.json`): `nordarch proposal add ...` (t.ex. `learning <kloss> --rule "..."` eller `allow-dup <symbol>`)
  - Aktivt uppdragslås & omfångsvakt: `nordarch mission start|show|check|clear`
  - Deterministisk uppgiftsstart: `nordarch task "<fråga>" [--limit N]`
  - Guidad åtgärdsplan (minsta sprängradie först): `nordarch plan [--limit N]`
  - Minnes-simulator före kodändring: `nordarch whatif move|edge ...`
  - Föreslå renaste delning av stor kloss: `nordarch split <kloss> [--groups N]`
  - SQL läs/skriv-karta & mjuka `.axaml`-bindningstips: `nordarch dataflow`
  - Exportera Stadsplanen som fristående SVG: `nordarch export --format svg --out docs/stadsplan.svg`
- Läs alltid de faktiska filerna du ändrar före redigering — kontrakt och sammanfattningar ersätter inte källkod.
- Före leverans/commit: `nordarch check --strict` och `nordarch review --base main --strict` ska passera utan blockerande avvikelser.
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
  - Risk radar — prioritize where the next hour helps most: `nordarch hotspots [--days 30|90]`
  - Search implicit state (global state, clock/random/env, optional `--kind flags`): `nordarch state [--pure]` *(optionally set `"forbid_pure_implicit_state": true` under `rules` in `docs/arch.json` to guard `"pure"` blocks automatically)*
  - Delivery & contract guard against Git baseline: `nordarch review --base main [--strict]`
  - Canonical write guard (`canonical_blocks`): `nordarch guard --changed` (or `--file <file> --stdin` / `--hook-stdin`, `exit 2` on new violation; severities: `block`, `ratchet`, `warn`)
  - Automatic duplicate detection (Layer 1, structure + name/signature/calls): `nordarch dupes [--file <file>] [--base main] [--zone <id>] [--threshold 0.85] [--strict] [--json]` (exceptions: `nordarch dupes allow|restore <key>`)
  - Exclude third-party/generated paths in `meta.exclude_paths`: `nordarch exclude add|remove <pattern>` *(primarily for imported third-party code or generated files — **never** use it to hide cycles, line-limit violations, or other architecture issues in your own code).*
  - Inspect flow budgets or matrix gaps: `nordarch flow [id]` / `nordarch matrix --gaps`
  - Compare against Git base & health trend: `nordarch diff --base main --strict` / `nordarch trend --limit 6`
  - Submit proposals to Morning Inbox (without mutating `docs/arch.json`): `nordarch proposal add ...` (e.g. `learning <block> --rule "..."` or `allow-dup <symbol>`)
  - Active mission lock & scope guard: `nordarch mission start|show|check|clear`
  - Deterministic task starter: `nordarch task "<query>" [--limit N]`
  - Guided remediation plan (lowest blast radius first): `nordarch plan [--limit N]`
  - In-memory simulator before editing: `nordarch whatif move|edge ...`
  - Suggest clean split of a large block: `nordarch split <block> [--groups N]`
  - SQL read/write map & soft `.axaml` binding hints: `nordarch dataflow`
  - Export standalone City Plan SVG: `nordarch export --format svg --out docs/city_plan.svg`
- Always read the actual files you modify before editing — contracts and summaries do not replace source code.
- Before finishing any change, run `nordarch check --strict` and `nordarch review --base main --strict` (must exit 0).
```

---

## 4. Kvalitetshook / Release-gate (1–2 rader)

**PowerShell (stopp-hook eller release-skript på Windows):**

```powershell
& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw "Arkitekturkontroll misslyckades!" }
& nordarch guard --changed --lang sv; if ($LASTEXITCODE -ne 0) { throw "Skrivvakt (canonical_blocks) blockerade ändringen!" }
& nordarch review --base main --strict; if ($LASTEXITCODE -ne 0) { throw "Leverans- och kontraktsgranskning blockerad!" }
```

**POSIX / Git pre-commit / CI:**

```sh
set -e
nordarch guard --changed
nordarch check --strict
nordarch review --base main --strict
```

*(Tips: `nordarch setup --hooks --write` skapar både `.agents/hooks.json` med direkt `nordarch guard --hook-stdin` och `.githooks/pre-commit`; aktivera Git-hooken med `git config core.hooksPath .githooks`.)*

*(Tips: `review` utan `--strict` ger alltid exit `0` för en snabb överblick; med `--strict` stoppar den endast vid blockerande brott som brutna kontrakt eller nya röda arkitekturfel.)*

---

## 5. Kort AI-minne utan tokentull (Handover & Kloss-lärdomar)

Håll minnet som vanliga, små Markdown-filer i repot — **inga dolda databaser** och inga långa chatt-historiker att mata in på nytt:

### Svenska
- **10-sekunders `docs/HANDOVER.md`:** Håll filen kort (nuläge, senaste verifiering, nästa steg) och länka in den i `docs/arch.json` under `docs[]`. Då hittar både människor och nya AI-chattar direkt rätt med `nordarch find handover`.
- **Kloss-lärdomar via Morgonfacket:** När en AI-agent stöter på en viktig regel eller fallgrop i en byggkloss lämnar den ett förslag utan att röra `docs/arch.json` direkt:
  ```powershell
  nordarch proposal add learning <kloss> --rule "Kort regel eller beslut att komma ihåg."
  ```
  När du godkänner förslaget med 1 klick i Inkorgen sparas regeln i `docs/learnings/<kloss>.md` och matas därefter **automatiskt** in i `nordarch brief <kloss>`.
- **Princip:** AI-agenter föreslår — människan godkänner. Allt är läsbart i vanliga textredigerare och t.ex. Obsidian.

### English
- **10-second `docs/HANDOVER.md`:** Keep one short status file (current state, latest verification, next step) and index it under `docs[]` in `docs/arch.json` so every new AI session starts on the right foot.
- **Block learnings via the Morning Inbox:** When an agent discovers a subtle invariant or pitfall inside a block, it proposes a rule without mutating `docs/arch.json` directly:
  ```powershell
  nordarch proposal add learning <block> --rule "Short rule or decision worth remembering."
  ```
  Approving it with one click in the UI Inbox appends the rule to `docs/learnings/<block>.md`, which is automatically included in future `nordarch brief <block>` calls.
- **Principle:** Agents propose, humans approve. Plain local Markdown files — zero hidden databases or vendor lock-in.

---

## 6. Färdigt dag-1-startpaket / Day-1 Pro Agent Starter Kit (`templates/agent-starter/`)

För en komplett, helt projektrensad uppsättning regler från dag 1 (`arch.starter.json`, `MASTERPLAN.md`/`HANDOVER.md`/`DECISIONS.md` med rullande storlekstak, funktionsmappar, mjuk `600` / hård `800` radgräns utan ping-pong-splits, noll `_suppress*`-flaggor, plug-and-play `hooks.json` med Git-skydd, fail-closed commit-spärrar och fullfils skrivskydd, dubbel oberoende granskning, 6 skärmdumpsfrågor samt 4 färdiga dag-1-promptar):

- Översikt, snabbstart & dag-1-promptar: [`templates/agent-starter/README.md`](../templates/agent-starter/README.md)
- Startmall för arkitekturkarta: [`templates/agent-starter/arch.starter.json`](../templates/agent-starter/arch.starter.json)
- Svenska mallar: [`templates/agent-starter/sv/`](../templates/agent-starter/sv/)
- English templates: [`templates/agent-starter/en/`](../templates/agent-starter/en/)
- Plug-and-play hooks (`hooks.json`, PowerShell & POSIX): [`templates/agent-starter/hooks/`](../templates/agent-starter/hooks/)
