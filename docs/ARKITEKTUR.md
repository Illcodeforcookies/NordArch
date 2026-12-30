# ARKITEKTUR — NordArch

> **En enda sanning:** NordArch äter sin egen hundmat från Dag 1. Alla zoner, tillåtna beroenden, sidovärldsregler (`forbid_tag_deps`), flödesbudgetar och den levande Byggkloss-kartan definieras i **[docs/arch.json](arch.json)** — aldrig i en dubblerad tabell här.

---

## 1. Översikt & teknikval
- **Syfte:** Lokalt, deterministiskt One-Page-arkitekturverktyg med två gränssnitt mot samma sanning: ett 10-sekunders **Människo-UI** utan hårboll och ett token-snålt **Agent-CLI** (`< 50 ms`).
- **Teknikstack (Spår 1, låst i `D2`):**
  - **Kärna & CLI (`nordarch.exe`):** 100 % ren Rust utan C-kompilatorkrav med MIT/Apache-2.0-crates (`serde`, `serde_json`, `walkdir`, `globset`, `syn`, `rustpython-parser`, `oxc_parser`, `tiny_http` m.fl.). Täcker Python, Rust, C#/Avalonia, TypeScript/JavaScript och SQL (SQLite 3/PostgreSQL). Ger ~8–30 ms i vanliga Agent-CLI-frågor (`check`, `overview`, `task`, `brief`, `focus`, `api`, `refs`, `impact`, `path`, `why`, `mission`, `plan`, `whatif`, `split`, `dataflow`, `state`, `cleanup`, `exclude`, `export`), **~26 ms** varm dubblettdetektering i 4 språk (`dupes`, Band-LSH + hybridlikhet utan sidocache) samt commit-cachad skrivskyddad Git-analys (`review`, `diff`, `heat`, `hotspots`, `trend`).
  - **Människo-UI (`ui/`) & Fönsterapp (`nordarch-app.exe`):** Byggfri HTML5 Canvas + CSS + rena ES-moduler (0 Node.js, 0 Electron), inbäddad i `nordarch.exe` och `nordarch-app.exe` (terminalfri startare med omsättnings-säker automatisk nedstängning) med valbar webbläsare (*Edge*/*Chrome* appfönster eller datorns standardwebbläsare), lugnt **3-läges UI** (**Karta · Godkänn · Nästa steg**) + **Portfölj**, **Uppdragslås**, **Tänk om?**, **Klyv klossen**, **Åtgärdsplan**, **Dataflöde**, **Riskradar**, **Tillstånd**, levande flöden med stegbudget, enhetliga SV/EN-språkkataloger (`locales/sv.json`, `locales/en.json` via `schema_i18n.rs`), 7 färgteman (*Obsidian Charcoal* som mörk standard, *Nordic Pine & Brass*, *Nordic Slate*, *Nordic Blueprint*, *Nordic Paper*, *Högkontrast*, *Färgblind*), mapputforskare med 1-klicks skrivskyddad in-memory förhandsvisning utan `docs/arch.json`, Morgonfack (`Inkorg` med 1-klicks `Undanta mapp`/`Undanta fil`), interaktiv hantering av **Undantagna sökvägar** (`meta.exclude_paths`), **Städkoll**, klickbara pilar, **Hetta**-värmelins, Git-spöklager, hälsotrend och 1-klicks PNG/SVG-export.
  - **Licensregel:** Endast MIT, BSD, Apache-2.0, Boost och ISC. GPL, LGPL och EPL (t.ex. `ELK`/`Graphviz`) är förbjudna; skikt-/kvarterslayout byggs deterministiskt i egen modul.

---

## 2. Ägarskaps-split (1 skrivägare per fil)
- **`docs/arch.json`** *(versioneras i Git)* — Enda sanningen för avsikt, zoner, sidovärldsregler, byggklossar, flöden, kantfallsmatriser, undantag (`allow_unused`, `allow_duplicate_pairs`) samt valfria `meta.exclude_paths` (glob-undantag, primärt för tredjeparts-/genererad kod — aldrig för att dölja regelbrott i egen kod, även stödda i `includes`-fragment). Innehåller aldrig radantal, fillistor eller pixlar.
- **`docs/learnings/*.md`** *(versioneras i Git)* — Godkända kloss-regler som automatiskt matas in i `nordarch brief <kloss>`.
- **`docs/arch.layout.json`** *(valfri i Git)* — Endast kvarterspositioner (`5–10` kvarter), vikta grupper och tema. **AI:n öppnar aldrig denna fil (0 tokens).** Kan raderas utan dataförlust.
- **`.nordarch/observed.json`** *(git-ignorerad)* — Kodskannerns cache (faktiska filer, radantal, AST-importer, symboler och dubblettfingeravtryck; byggs om automatiskt på `< 50 ms`).
- **`.nordarch/git_cache/`** *(git-ignorerad)* — Commit-nycklad Git-cache (max 10 poster, snabbar upp `review`, `diff` och `heat`).
- **`.nordarch/mission.json`** *(git-ignorerad)* — Aktivt uppdragslås och omfångsregler för pågående uppgift.
- **`.nordarch/perf.json`** *(git-ignorerad)* — Valfria verkliga flödestider bredvid planerad stegbudget.
- **`.nordarch/proposals/*.json`** *(git-ignorerad)* — Förslag från parallella AI-agenter i worktrees (nya klossar, driftmappning, dubblettundantag, kantfall och kloss-lärdomar) som godkänns med 1 klick i Morgonfacket.

**Skrivskyddad skanning av andra projekt:** `nordarch` ska via `--root <mapp>`, `--arch <fil>` och separat cache-läge alltid kunna skanna t.ex. `NorthImprove` och `NordPillar` utan att någonsin skapa eller ändra en enda fil i målmappen.

---

## 3. Körning & verifiering
*(Cargo-cache hålls alltid på `D:\.cargo`; samtliga kommandon nedan är aktiva i `scripts/verify-release.ps1`.)*

- **Bygge (0 varningar):** `cargo clippy --all-targets -- -D warnings`
- **Tester:** `cargo test`
- **Egen arkitekturvakt:** `cargo run -- check --strict`
- **Fullt release-kvitto:** `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\verify-release.ps1`

---

## 4. Kärnprinciper & kvalitetsrytm
1. **En sanning per byggkloss:** Kontrollera `docs/arch.json` (eller `nordarch find`) *före* ny kod. Dubbelkoda aldrig — återanvänd eller utöka befintlig kloss och uppdatera `docs/arch.json` i samma leverans.
2. **Riktig modularitet:** Håll egna filer i `src/`, `ui/`, `tests/` och `scripts/` `<= 600` rader.
3. **Determinism & isolering:** Inget dolt muterbart globalt tillstånd i beräknings- och analyslogiken; all sortering (JSON, grafnoder, CLI-rader) ska vara 100 % deterministisk.
4. **Svit-principen:** `NordArch` och `NorthImprove` importerar **aldrig** varandra i kod — hela kopplingen är det öppna filkontraktet `docs/arch.json`.
5. **3:1-rytm & dubbel granskning:** Varje etapp avslutas med `verify-release.ps1` samt oberoende `granska-kod` + `granska-funktion`. Efter var **3:e** större funktionsleverans körs **1** kort städrunda utan nya funktioner.
