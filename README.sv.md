<div align="center">

<img src="ui/favicon.svg" width="84" height="84" alt="NordArch logotyp" />

# NordArch

**En deterministisk överblickskarta för människor och snabba arkitekturräls för AI-agenter — byggd på en enda gemensam sanning.**

[![Version](https://img.shields.io/badge/release-v2.0.0-d9a441?style=flat-square)](https://github.com/Illcodeforcookies/NordArch/releases)
[![Ren Rust](https://img.shields.io/badge/byggd%20i-Ren%20Rust-1b1e23?style=flat-square&logo=rust)](Cargo.toml)
[![Noll Node/Electron](https://img.shields.io/badge/UI-Canvas%20%C2%B7%20Noll%20Node%2FElectron-3b82f6?style=flat-square)](ui/index.html)
[![CLI-hastighet](https://img.shields.io/badge/CLI%2Dstart-~6.6%20ms-22c55e?style=flat-square)](#prestanda--byggprinciper)
[![Språk](https://img.shields.io/badge/AST-Rust%20%C2%B7%20TS%2FJS%20%C2%B7%20Python%20%C2%B7%20C%23%20%C2%B7%20SQL-64748b?style=flat-square)](#språkstöd--djupanalys)
[![Licens](https://img.shields.io/badge/licens-FSL--1.1--MIT-8b92a3?style=flat-square)](LICENSE)

*[English](README.md) · Svenska*

[Kom igång](#kom-igång-på-60-sekunder) · [Visuell rundtur](#visuell-rundtur--nordarch-20) · [Koppla in AI-agenter](#koppla-in-ai-agenter) · [Proffsregler](templates/agent-starter/README.md) · [5-stegsloopen](#5-stegsloopen-för-ai-agenter) · [CLI-referens](#komplett-cli-referens) · [Filägarskap](#filstruktur--ägarskap)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshot-map.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshot-map-light.png" />
  <img alt="NordArch 2.0 Fast Stadsplan" src="docs/assets/screenshot-map.png" width="100%" />
</picture>

</div>

---

## Varför NordArch?

AI-agenter kodar snabbt — men är ökända för att tyst bryta sönder arkitekturen. Utan en gemensam karta bränner de tusentals tokens på att leta i slumpvisa filer, ändrar i fel delar av projektet, skapar cirkelberoenden och bryter publika kontrakt.

**NordArch 2.0** läser din kodbas lokalt och jämför verkligheten mot en liten, maskinläsbar fil: **`docs/arch.json`**. Människor och AI-agenter tittar på exakt samma sanning.

| Utan NordArch | Med NordArch 2.0 |
| :--- | :--- |
| Agenter söker igenom dussintals filer varje runda | **`nordarch task` & `nordarch brief`** ger rätt klossar, kontrakt, dokument, lärdomar och tester på millisekunder |
| Ändringar spiller över till orelaterade moduler | **Uppdragslås (`mission`)** spärrar omfång, brutna kontrakt och nya röda arkitekturfel |
| Misstag upptäcks först efter att koden redan ändrats | **`whatif`** simulerar flytt av kloss eller ny pil direkt i minnet — **noll diskskrivningar** |
| Hårbollskartor som ingen orkar läsa | Lugnt **3-lägesgränssnitt** (**Karta · Godkänn · Nästa steg**) i ren HTML5 Canvas, utan Node.js eller Electron |
| Långsamma omkörningar över Git-historik | **Commit-cachad Git-analys** gör `review`, `diff` och `heat` **4,8×–11,3×** snabbare |
| Tyst arkitekturförfall över tid | **`review --strict`**, **`dupes`**, **`hotspots`**, **`heat`**, **`state`**, **`cleanup`** och **`plan`** fångar avvikelser direkt |
| Återuppfunna hjälpfunktioner mellan klossar | **`nordarch dupes`** fångar kopierade, omdöpta och omskrivna funktioner i Rust, Python, C# och TS/JS på millisekunder — lokalt och deterministiskt |

---

## Visuell rundtur — NordArch 2.0

NordArch 2.0 skalar ner gränssnittet till en lugn **10-sekundersöverblick** med tre tydliga lägen: **Karta** (förstå & simulera), **Godkänn** (granska ändringar, spöklager, Morgonfack & Uppdragslås) och **Nästa steg** (åtgärdsplan, riskradar, ändringshetta, städkoll, implicita tillstånd, dataflöde & trend). Dessutom finns **Portfölj**-vy över lokala projekt, **7 inbyggda teman** (*Obsidian Charcoal*, *Nordic Paper*, *Nordic Pine*, *Nordic Slate*, *Nordic Blueprint*, *Högkontrast*, *Färgblind*), 1-klicks skrivskyddad förhandsvisning samt export till **PNG / SVG**.

| Levande flöden & stegbudget | Minnes-simulator (*What-If*) |
| :---: | :---: |
| ![NordArch levande flödeslager med stegnummer och tidsbudget](docs/assets/screenshot-flows.png) | ![NordArch What-If-simulator som fångar cirklar och regelbrott utan diskändring](docs/assets/screenshot-whatif.png) |
| Stegnummer (`1 → 2 → 3 → 4`), tidsbrickor på pilarna och planerad mot faktisk budget direkt på kartan. | Pröva att dra en pil (`schema → analyzer`) eller flytta en kloss innan du skriver en enda rad kod: `ΔR +26`, `25 nya cirklar` och berörda tester. |

| Godkänn · Uppdragslås | Ändringshetta & dolda Git-kopplingar |
| :---: | :---: |
| ![NordArch Godkänn-läge med Uppdragslås](docs/assets/screenshot-mission.png) | ![NordArch Ändringshetta och dolda Git-kopplingar](docs/assets/screenshot-heat.png) |
| Lås vilka klossar som får röras, stoppa brutna kontrakt och nya röda fel och fånga ändringar utanför uppdraget. | Hitta heta klossar (30/90 dagar) och par som ändras ihop i Git **utan** direkt kodpil — med 1-klicks AI-uppdrag. |

| Riskradar · Hotspots | Nordic Paper (ljust) & 7 teman |
| :---: | :---: |
| ![NordArch Riskradar](docs/assets/screenshot-hotspots.png) | ![NordArch Nordic Paper ljust tema](docs/assets/screenshot-map-light.png) |
| Rankar deterministiskt var nästa timme gör störst nytta utifrån hetta, sprängradie, storlek, testluckor och fynd. | Skarpa ljusa och mörka teman (*Obsidian Charcoal*, *Nordic Paper*, *Nordic Pine*, *Nordic Slate*, *Nordic Blueprint*, *Högkontrast*, *Färgblind*). |

---

## Kom igång på 60 sekunder

### Alternativ 1 — Windows-installer eller portabel ZIP (ingen Rust krävs)
Ladda ner **2.0.0** från **GitHub Releases**:
- **`NordArch-Setup-2.0.0-x64.exe`** — Vanligt installationsprogram (svenska/engelska, valfri mapp, Startmeny-genväg, valfri `PATH` och ren avinstallation).
- **`NordArch-2.0.0-win-x64-portable.zip`** — Fristående portabelt paket med `install-portable.ps1` och `uninstall-portable.ps1`.
- **`SHA256SUMS.txt`** — SHA-256-kontrollsummor för nedladdningarna.

### Alternativ 2 — Bygg från källkod
Kräver [Rust](https://www.rust-lang.org/) (ingen C-kompilator, ingen Node.js, ingen Electron):

```powershell
cargo install --path .
```

Det installerar två program:
- **`nordarch`** — Snabbt Agent-CLI och lokal webbserver.
- **`nordarch-app`** — Terminalfri fönsterstartare för Windows.

### Öppna ditt första projekt på 10 sekunder
```powershell
# Förhandsvisa valfri kodmapp skrivskyddat (skriver 0 filer)
cd sökväg\till\ditt-projekt
nordarch ui

# Eller dubbelklicka på nordarch-app.exe (skapa Startmeny-genväg en gång via scripts/install.ps1 -CreateShortcut)
```

---

## Koppla in AI-agenter

Ge **alla** AI-kodagenter direkt arkitekturkoll, hårda omfångsräls och bestående projektminne — på under en minut.

### Steg 1 — 1-kommandos uppstart i projektet
```powershell
# 1. Förhandsgranska (skriver 0 filer)
nordarch setup --lang sv

# 2. Skapa docs/arch.json, AGENTS.md-regler och kontrollhook
nordarch setup --write --lang sv

# 3. Verifiera att allt är grönt
nordarch check --strict --lang sv
```
*(Vill du bara skapa `docs/arch.json` utan hook/regeltext? Kör `nordarch init --write --lang sv`.)*

### Steg 2 — Lägg in regeln i ditt AI-verktyg

| Verktyg | Var regeltexten ska ligga | Rekommenderad hook / gate |
| :--- | :--- | :--- |
| **Claude Code** | `CLAUDE.md` (klistra in blocket eller länka `@AGENTS.md`) | Stopp-hook eller Bash-hook med `nordarch check --strict` och `nordarch review --base main --strict` |
| **Cursor** | `AGENTS.md` eller `.cursor/rules/nordarch.mdc` | Pre-commit / task som kör `check --strict` + `review --strict` |
| **Antigravity / Codex / Windsurf** | `AGENTS.md` (projektroten) | Stopp-hook eller pre-commit med `check --strict` + `review --strict` |
| **GitHub Copilot** | `.github/copilot-instructions.md` | GitHub Actions PR-gate (exempel i Steg 5) |
| **CI / Gemensamt repo** | `AGENTS.md` + `docs/arch.json` | Git `pre-commit`-hook + CI-steg (exitkod `0`/`1`) |

### Steg 3 — Färdig regeltext för `AGENTS.md` / `CLAUDE.md`

```markdown
## Arkitektur & Token-snål navigation (NordArch)
- Före ändring eller läsning av många källfiler: fråga `nordarch` först:
  - Starta uppgift (klossar, kontrakt, dokument, tester): `nordarch task "<fråga>" [--limit N]`
  - Kompakt karta: `nordarch overview`
  - 1-anrops brief (regler, kontrakt, lärdomar, tester, luckor & cirkelklipp): `nordarch brief <kloss|fil>`
  - Detaljer / signaturer / anropare: `nordarch focus <kloss>` | `nordarch api <kloss|fil>` | `nordarch refs <symbol>`
  - Sprängradie, tillåten pil & exakta symboler: `nordarch impact <kloss>` | `nordarch path <A> <B>` | `nordarch why <A> <B>`
  - Aktivt uppdragslås (omfångsvakt): `nordarch mission start|show|check|clear`
  - Simulera före kodändring (0 diskändringar): `nordarch whatif move <kloss> <zon>` | `nordarch whatif edge <A> <B>`
  - Prioriterad åtgärdsplan & delningsförslag: `nordarch plan [--limit N]` | `nordarch split <kloss> [--groups N]`
  - Djupkoll: `nordarch dataflow` | `nordarch state [--pure]` | `nordarch cleanup` | `nordarch hotspots` | `nordarch heat [--days 30|90]`
  - Dubblettdetektering (lokalt, Lager 1): `nordarch dupes [--file <fil>] [--base main] [--strict]` *(undantag: `nordarch dupes allow|restore <nyckel>`)*
  - Flöden, kantfall, Git-diff & trend: `nordarch flow [id]` | `nordarch matrix --gaps` | `nordarch diff --base main --strict` | `nordarch trend`
  - Lämna förslag utan att röra `docs/arch.json`: `nordarch proposal add learning <kloss> --rule "..."`
  - Undanta endast tredjeparts-/genererad kod: `nordarch exclude add|remove <mönster>` *(aldrig för att dölja egna arkitekturfel)*
- Läs alltid de faktiska filerna du ändrar före redigering — sammanfattningar ersätter inte källkod.
- Före leverans eller commit ska `nordarch check --strict` och `nordarch review --base main --strict` passera (exit 0).
```

*(Kompletta mallar på både svenska och engelska finns i [docs/AGENT_SETUP.md](docs/AGENT_SETUP.md).)*

### Steg 4 — 5-stegsloopen för AI-agenter

```mermaid
flowchart LR
    T["1. task\nHitta rätt klossar & tester"] --> M["2. mission start\nLås omfång & regler"]
    M --> W["3. whatif\nSimulera före ändring"]
    W --> E["4. Ändra med brief\nLäs källkod, håll det litet"]
    E --> G["5. check + review\n0 röda & 0 brutna"]
```

Riktig, oredigerad körutdata från **NordArch 2.0.0** på sig själv:

**1. Starta uppgiften (`nordarch task`)** — rätt klossar, kontrakt, dokument och tester direkt:
```text
$ nordarch task "whatif" --limit 3
TASK "whatif": CONFIDENT | blocks=3 files=18 docs=10 tests=31
BLOCKS (3):
- analyzer (p=23, L1 analysis) [contract:simulate_whatif, file:analyzer_whatif.rs, symbol:simulate_whatif]
- agent_format (p=16, L1 adapters) [contract:format_whatif, symbol:format_whatif]
- ui (p=5, L2 interface) [contract:runWhatifSimulation]
KEY FILES: analyzer.rs, analyzer_whatif.rs, analyzer_api.rs, analyzer_brief.rs, analyzer_cleanup.rs, analyzer_cycle_cut.rs, (+12)
NEIGHBORS: agent_format(6), analyzer(6), local_server(6), main(0), schema(6), storage(6)
... (+2 more; use --json)
```
*(Om en fråga är vag eller oavgjord varnar NordArch uttryckligen med `AMBIGUOUS` i stället för att låta agenten gissa.)*

**2. Lås uppdraget (`nordarch mission start`)** — brutna kontrakt och nya röda fel stoppas som standard:
```powershell
nordarch mission start --title "Lägg till CSV-export" --blocks analyzer,agent_format --forbid-new-edges-out
```
*(Kör `nordarch mission check` när som helst; den ger exitkod `1` om agenten går utanför omfånget, bryter kontrakt, skapar nya röda fel eller drar en ny utgående pil. Rensa med `nordarch mission clear` när uppgiften är klar. Standardspärrarna lossas bara uttryckligen med `--allow-breaking` eller `--allow-new-red`.)*

**3. Simulera före kodändring (`nordarch whatif`)** — noll diskskrivningar:
```text
$ nordarch whatif edge schema analyzer
WHATIF FAIL · ΔR +26 · ΔY +0 · 25 new cycles
Lägg till kant 'schema' -> 'analyzer': ΔR +26, ΔY +0, 25 nya cirklar
AFFECTED BLOCKS: agent_format, analyzer, local_server, main, scanner_cs, scanner_py, scanner_rs, scanner_sql, (+3)
AFFECTED TESTS: tests/agent_format_tests.rs, tests/analyzer_edge_tests.rs, tests/analyzer_layout_tests.rs, tests/analyzer_tests.rs, tests/architecture_guard_tests.rs, tests/brief_tests_cycle_cut_tests.rs, (+31)
NEW CYCLE: src/analyzer.rs -> src/analyzer_dataflow.rs -> src/schema.rs -> src/analyzer.rs
... (+50 more; use --json)
```

**4. Arbeta rent med `nordarch brief <kloss>`** — ett anrop ger regler, grannkontrakt, lärdomar, tester, luckor och cirkelklipp; läs sedan alltid filerna du ska ändra.

**5. Kontrollera före commit (`nordarch check --strict` & `nordarch review`)**:
```text
$ nordarch check --strict
OK 168 files · 12 blocks · 0 red · 0 yellow

$ nordarch review --base HEAD~1
REVIEW vs HEAD~1: WARN | breaking=0 changed=0 added=1 · +R=0 +Y=0 +viol_edge=0 · untested=1
CONTRACT CHANGES (1):
- [ADDED] schema slugify_mission_id (added) schema_v2.rs
AFFECTED TESTS (5):
- agent_format: agent_format_tests.rs, brief_tests_cycle_cut_tests.rs, cleanup_tests.rs, contracts_and_api_tests.rs, (+11)
- analyzer: analyzer_tests.rs, agent_format_tests.rs, analyzer_edge_tests.rs, analyzer_layout_tests.rs, (+27)
- local_server: cleanup_tests.rs, contracts_and_api_tests.rs, edge_why_tests.rs, exclude_paths_tests.rs, (+9)
... (+3 more; nordarch review --json)
```

### Steg 5 — Automatiska spärrar (Hooks & CI)

**PowerShell (stopp-hook eller release-skript på Windows):**
```powershell
& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw "Arkitekturkontroll misslyckades!" }
& nordarch review --base main --strict; if ($LASTEXITCODE -ne 0) { throw "Leverans- och kontraktsgranskning blockerad!" }
```

**POSIX / Git `pre-commit`-hook:**
```sh
#!/usr/bin/env sh
set -e
nordarch check --strict
nordarch review --base main --strict
```

<details>
<summary><strong>GitHub Actions PR-gate (klicka för att visa)</strong></summary>

```yaml
name: Architecture Gate
on: [pull_request]
jobs:
  nordarch:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      # Installera eller cacha din byggda nordarch-binär och kör:
      - run: nordarch check --strict
      - run: nordarch review --base origin/main --strict
```

</details>

### Steg 6 — Bestående AI-minne utan tokentull
Inga vektordatabaser, ingen inlåsning, inga jättelånga promptar — bara vanlig Markdown i repot:
1. **`docs/HANDOVER.md`:** Håll en kort 10-sekunders statusfil (nuläge, senaste verifiering, nästa steg) länkad i `docs[]` i `docs/arch.json` så varje ny chatt startar rätt.
2. **Kloss-lärdomar via Morgonfacket:** När en agent upptäcker en viktig regel eller fallgrop lämnar den ett förslag utan att röra `docs/arch.json`:
   ```powershell
   nordarch proposal add learning <kloss> --rule "Kort regel eller beslut att komma ihåg."
   ```
   Godkänn med ett klick under **Godkänn → Inkorg** i gränssnittet. Regeln sparas i `docs/learnings/<kloss>.md` och följer **automatiskt** med i framtida `nordarch brief <kloss>`.
3. **Princip:** *AI-agenter föreslår — människan godkänner.*

### Steg 7 — Färdigt dag-1-startpaket med proffsregler (`templates/agent-starter/`)
Startar du ett nytt projekt och vill ha beprövade ingenjörsspärrar från dag 1? Kopiera vårt helt projektrensade **[dag-1-startpaket](templates/agent-starter/README.md)** ([`arch.starter.json`](templates/agent-starter/arch.starter.json) · [Svenska](templates/agent-starter/sv/) · [English](templates/agent-starter/en/) · [Hooks](templates/agent-starter/hooks/)) rakt in i ditt repo:
- **Färdig arkitekturmall & rullande dokument:** `arch.starter.json` (`foundation → core → adapters → interface`, flödesbudget, kantfallsmatris) samt `MASTERPLAN.md`, `HANDOVER.md` och `DECISIONS.md` med storlekstak (`≤ 38–45 KB`).
- **Ren struktur & inga fulhack från dag 1:** funktionsmappar (`Features/<Funktion>/`) utan korsberoenden mellan syskonmappar, max 40 filer/mapp, max 40 publika medlemmar per ViewModel/Controller, mjuk **600** / hård **800** radgräns (utan ping-pong `*Ops`-splits), noll `_suppress*`-/`_isUpdating*`-flaggor och noll tomma `catch`-block.
- **Plug-and-play-hooks (`hooks.json`):** Git-skydd (stoppar force-push, `--no-verify`, direkt push till `main` och hemligheter), fail-closed `nordarch` commit-spärr (PowerShell `-HookMode` + POSIX), filstorleksvarning och fullfils skrivskydd.
- **Dubbel oberoende granskning & snabbpromptar:** kodgranskare (*storbildsfråga om skuld* som P1-spärr) + funktions-/bildgranskare (6 tvingande frågor på `1440×800 px`-skärmdumpar), **3:1-städrytm** och 4 färdiga dag-1-promptar att klistra in direkt.

---

## Språkstöd & djupanalys

Samtliga skannrar är skrivna i **ren Rust** utan externa körtidsberoenden:

| Språk / format | Vad NordArch plockar ut |
| :--- | :--- |
| **Rust** (`syn`) | Moduler, importer, publika kontrakt, signaturer, radnummer, korsfilsreferenser, tester, implicita tillstånd, dubblettfingeravtryck |
| **TypeScript / JavaScript** (`oxc_parser`) | ESM/CommonJS-importer, exporter, signaturer, referenser, implicita tillstånd, dubblettfingeravtryck |
| **Python** (`rustpython-parser`) | Importer (inkl. PEP 701 f-strängar & relativa importer), funktioner/klasser, kontrakt, tester, implicita tillstånd, dubblettfingeravtryck |
| **C# & Avalonia** (`.sln`, `.csproj`, `.cs`, `.axaml`) | Lösnings-/projektgruppering, namnrymder, `using`-pilar, SQL-gränsskydd, `.axaml`-bindningstips, dubblettfingeravtryck |
| **SQL** (SQLite / PostgreSQL) | Tabell-läsningar (`sql_read::`), skrivningar (`sql_write::`), referenser (`sql_ref::`) och flerskrivarkontroll (`dataflow`) |

---

## Komplett CLI-referens

Alla kommandon stöder `--json`, `--lang sv|en` (standard: `en`), `--max-tokens <N>` och skrivskyddad `--root <mapp>`.

| Grupp | Kommandon |
| :--- | :--- |
| **Start & karta** | `init [--write] [--force]` · `setup [--write] [--force]` · `check [--strict]` · `overview [--zone <id>]` · `find <ord>` · `focus <kloss\|fil>` · `export [--format svg] [--out <fil>]` |
| **AI-räls (2.0)** | `task "<fråga>" [--limit N]` · `brief <kloss\|fil>` · `mission start\|show\|check\|clear` · `plan [--limit N]` |
| **Kontrakt & navigation** | `api <kloss\|fil>` · `refs <symbol>` · `impact <kloss\|fil>` · `path <A> <B>` · `why <A> <B>` · `flow [id]` · `matrix [id\|kloss] [--gaps]` |
| **Djupanalys (2.0)** | `whatif move <kloss> <zon>` · `whatif edge <A> <B>` · `split <kloss> [--groups N]` · `dataflow` · `state [kloss] [--kind global\|env\|flags\|all] [--pure] [--strict]` |
| **Git-vakter & kvalitet** | `review [--base <ref>] [--strict]` · `dupes [--file F] [--base R] [--threshold 0.85] [--strict] [allow\|restore <k>]` · `diff [--base <ref>] [--strict]` · `heat [--days 30\|90]` · `hotspots [--days N]` · `cleanup [kloss] [allow\|restore <k>]` · `trend [--limit N]` |
| **Ändringar & UI** | `block add\|update ...` · `drift approve\|reject ...` · `exclude add\|remove <glob>` · `matrix set ...` · `proposal add ...` · `ui [--port N] [--no-open]` |

**Vanliga flaggor:** `--root <mapp>` (externa mappar är skrivskyddade utan `--cache`), `--arch <fil>`, `--cache <fil>`, `--no-cache`, `--layout <fil>`, `--base <ref>`, `--file <fil>`, `--threshold <0..1>`, `--zone <id>`, `--days <N>`, `--min-commits <N>`, `--limit <N>`, `--groups <2–4>`, `--title`, `--blocks`, `--paths`, `--forbid-new-edges-out`, `--allow-breaking`, `--allow-new-red`, `--strict`, `--json`, `--lang sv|en`, `--version`.

<details>
<summary><strong>Undanta tredjeparts- och genererad kod (<code>meta.exclude_paths</code>)</strong></summary>

Hoppa över importerade tredjepartsbibliotek eller genererade mappar utan att tappa automatisk drift-upptäckt för resten av projektet:

```json
{
  "meta": {
    "roots": ["src"],
    "exclude_paths": ["src/ThirdParty/**", "vendor/**"]
  }
}
```

> **Regel:** `exclude_paths` är strikt avsett för importerad tredjepartskod eller genererade filer. Utvecklare och AI-agenter får **aldrig** använda det för att dölja cirklar, radgränsbrott eller andra arkitekturproblem i projektets egen kod.

Hantera undantag via `nordarch exclude add|remove <glob>` eller direkt i gränssnittet (**Översikt → Undantagna sökvägar**, eller 1-klicks **Undanta mapp** i Inkorgen).

</details>

---

## Filstruktur & ägarskap

NordArch separerar tydligt avsikt, personlig layout och ombyggningsbar cache:

| Fil / mapp | Versioneras i Git? | Syfte |
| :--- | :--- | :--- |
| `docs/arch.json` | Ja | Enda sanningen för zoner, regler, byggklossar, flöden, dokument och kantfall. |
| `docs/learnings/*.md` | Ja | Godkända kloss-regler som automatiskt följer med i `nordarch brief <kloss>`. |
| `docs/arch.layout.json` | Valfritt | Kvarterspositioner, vikta grupper och tema. Kan raderas utan dataförlust. |
| `.nordarch/observed.json` | Nej (git-ignorerad) | Inkrementell AST-cache (byggs om automatiskt på millisekunder). |
| `.nordarch/git_cache/` | Nej (git-ignorerad) | Commit-nycklad Git-cache (snabbar upp `review`, `diff` och `heat`). |
| `.nordarch/mission.json` | Nej (git-ignorerad) | Aktivt uppdragslås och omfångsregler för pågående uppgift. |
| `.nordarch/perf.json` | Nej (git-ignorerad) | Valfria uppmätta flödestider bredvid planerad stegbudget. |
| `.nordarch/proposals/*.json` | Nej (git-ignorerad) | Förslag från AI-agenter som väntar på 1-klicks godkännande i Morgonfacket. |

Mer teknisk dokumentation finns i [docs/ARKITEKTUR.md](docs/ARKITEKTUR.md).

---

## Prestanda & byggprinciper

- **Snabbt & lättviktigt:** **~6,6 ms** medianstarttid för release-CLI (`nordarch --version`), **~26 ms** varm dubblettkontroll över hela kodbasen (`nordarch dupes`) och **~19 ms** för en enskild fil (`dupes --file`). Ren Rust-binär + byggfritt HTML5 Canvas-UI med samlad SV/EN-katalog (`locales/*.json`) — **ingen Node.js, ingen Electron, ingen bakgrundsdatabas**.
- **Cachad Git-historik:** Commit-nycklad cache snabbar upp upprepade `review` / `diff` / `heat`-körningar med **4,8×–11,3×**.
- **Strikt självkontroll:** NordArch granskar sin egen arkitektur vid varje leverans — **168 källfiler**, **12 klossar**, **0 röda**, **0 gula**, **0 cirklar**, **0 städkoll-fynd** och alla käll-/UI-/test-/skriptfiler **≤ 600 rader**.
- **100 % lokalt & skrivskyddat som standard:** Förhandsvisa valfri kodmapp tryggt utan att röra en enda fil.

---

## Utveckling & verifiering

```powershell
# Kodkvalitet utan varningar
cargo clippy --all-targets -- -D warnings

# Kör alla tester
cargo test

# Kontrollera NordArchs egen arkitektur
cargo run --bin nordarch -- check --strict

# Full 6/6 release-verifiering (clippy, tester, check, filgränser, hemligheter/UTF-8, fart)
.\scripts\verify-release.ps1
```

---

## Licens

Projektet är licensierat under **Functional Source License, Version 1.1, MIT Future License (`FSL-1.1-MIT`)** — se [LICENSE](LICENSE) för fullständiga villkor.

- **Gratis för eget bruk:** Du får använda, ändra och köra NordArch fritt i eget arbete (även inom företag), utbildning och forskning.
- **Inga konkurrerande produkter:** Du får inte paketera, sälja eller erbjuda NordArch som en konkurrerande kommersiell produkt eller tjänst utan kommersiell licens. Kontakta rättighetsinnehavaren för kommersiell licensiering.
- **Blir MIT efter 2 år:** Varje släppt version övergår automatiskt till **MIT**-licens två år efter utgivningsdatumet.
- **Varumärke:** Namnet **NordArch** och tillhörande logotyper tillhör rättighetsinnehavaren och får inte användas för att marknadsföra konkurrerande produkter.

Samtliga tredjepartsberoenden använder enbart tillåtna öppna licenser (MIT, Apache-2.0, BSD, ISC, Unlicense/CC0) och finns dokumenterade i [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
