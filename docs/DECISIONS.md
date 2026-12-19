# Beslutslogg — NordArch

*Kort, kronologisk logg över viktiga vägval och **varför** de gjordes (`D1`, `D2`…).*

- **D1 (2026-12-17) — Projektstart, namnbyte (`NorthMap` → `NordArch`) & skrivskydd:**
  - Startade `D:\Projects\NordArch` från `D:\Projects\_ProjektMall` med säkerhetshooks, dubbel oberoende granskning och verifieringsskript anpassat för Rust + byggfri HTML5/CSS/JS (`ui/`).
  - Bytte projektnamn från arbetsnamnet `NorthMap` till `NordArch` för skarpare profil bredvid `NorthImprove` och `NordPillar`.
  - Lät **`docs/arch.json`** vara NordArchs egen maskinläsbara sanning för moduler och byggklossar redan från Dag 1 (`docs/ARKITEKTUR.md` hålls tunn för att undvika dubbel bokföring).
  - Låste hela **`D:\Projects\NordCivil*`-familjen** (mest kritiska projektet — får aldrig röras förrän NordArch är färdigt), `NorthImprove`, `NordPillar`, `_ProjektMall` och `_Ideer` som strikt skrivskyddade i regler och hooks.

- **D2 (2026-12-17) — Låsta vägval från förstudien (`utforska-forst` Steg 1–4):**
  - **1B (Låsta zoner + Sidovärldsskydd + Gult Morgonfack):** `docs/arch.json` lagrar bara avsikt och regler; privat filsplit i godkänd kloss ger Grönt, regelbrott/cirkel/`> 600` rader ger Rött, okänd ny fil ger Gult (Rött vid `--strict`).
  - **2B (Fast Stadsplan):** 4–10 låsta kvarter i skiktad ordning, kompakt 2D-rutnät, Grundplatta med port-märken och transitiv reduktion som standard mot hårbollsgrafer.
  - **3B (Byggkloss-först):** Zon → Byggkloss → Filer, men alltid exakt fil-/modulnivå under skalet för cirkel- och regelkontroll.
  - **4B (Röntgen + 4 snabbknappar):** Ingen frihandspil-ritning; i Fas 1 byggs röntgen + kvartersdragning + *"Kopiera AI-uppdrag"* före de 3 skrivande snabbknapparna i Fas 2.
  - **Teknikval (Spår 1):** Kompilerad Rust-kärna (`nordarch.exe`, `< 50 ms` CLI, 100 % MIT/Apache-2.0 inkl. `syn` & `rustpython-parser`) + byggfri HTML5 Canvas/CSS/ES-moduler i `msedge.exe --app` (0 Node.js, 0 Electron, 0 EPL/GPL-bibliotek).
  - **5B+5C (Ägarskaps-split + skrivskyddad extern skanning):** Skilda skrivägare (`docs/arch.json`, `docs/arch.layout.json`, `.nordarch/observed.json`, `.nordarch/proposals/*.json`), samt krav på `--root`/`--arch` så `NorthImprove` och `NordPillar` skannas 100 % skrivskyddat.

- **D3 (2026-12-17) — Licensspärr mot LGPL `malachite-bigint` & ren AST-separation i Etapp 2:**
  - `rustpython-parser 0.4.0` aktiverar som standard `malachite-bigint` (`LGPL-3.0-only`), vilket bryter mot vår licensregel. Vi låser därför `rustpython-parser = { version = "0.4", default-features = false, features = ["num-bigint"] }` (`MIT OR Apache-2.0`) och vaktar `Cargo.lock` med automatiskt spärrtest i `tests/architecture_guard_tests.rs`.
  - I AST-skannrarna hålls `imports`, `reexports` (`pub use` / `__all__` / `__init__.py`), `modules` (inkl. Rust `#[path = "..."]`) och `symbols` strikt åtskilda som rena (`pure`) strukturer, och `#[cfg(test)]`/`#[cfg(all(test, ...))]`/`#[test]` filtreras bort helt medan `#[cfg(not(test))]` bevaras — så fasader som `engine_math/src/lib.rs` och `engine_render/src/lib.rs` aldrig skapar falska cirklar i Etapp 3.

- **D4 (2026-12-17) — Direkt+re-export-graf, fil-acyklisk kärna & skrivskyddad extern `--root`-cache i Etapp 3:**
  - Vid re-export-upplösning i `analyzer` bevaras alltid både direktkanten (`from -> direct_file`) och den upplösta ursprungskanten (`from -> origin` med `via_reexport`), medan Rust-crate-rötter som enbart exponerar egna barnmoduler i samma kloss via `pub use` (t.ex. `engine_math/src/lib.rs` → `vec3.rs`) inte skapar falsk cirkelkant. Transitiv reduktion utförs på kondensations-DAG:en över SCC:er (iterativ Tarjan) så nåbarheten bevaras 100 % även vid cykler.
  - `schema` delades acykliskt i `schema_types.rs` ← `schema_validate.rs` ← `schema.rs` så `nordarch check --strict` på `NordArch` självt går rent (`0 red, 0 yellow`, aktivt i `scripts/verify-release.ps1`).
  - När `--root <extern_mapp>` anges utan `--cache` inaktiveras cacheskrivning automatiskt (`None`) så externa projekt (`NorthImprove`, `NordPillar`) aldrig riskerar att få `.nordarch/` skapad i sin mapp.

- **D5 (2026-12-17) — Lokal `tiny_http`-server, ren layoutmotor & byggfri Fast Stadsplan-UI i Etapp 4:**
  - Lade till `tiny_http = { version = "0.12", default-features = false }` (0 TLS/C-beroenden, 4 nya crates totalt: `tiny_http`, `ascii`, `chunked_transfer`, `httpdate` — samtliga MIT/Apache-2.0, totalt 71 verifierade tredjepartspaket i `THIRD_PARTY_NOTICES.md`).
  - Placerade all layoutberäkning (lagerrader, kompakt 2D-rutnät, `rel_x`/`rel_y`, bus-/portkoder `[SC]`, regelbrottsmarkering, sprängradie & förbjuden sammanfattning) i ren `pure`-modul (`src/analyzer_layout.rs` + `src/analyzer_layout_edges.rs`) så `ui/` inte duplicerar regelmotorn och `0` överlapp garanteras upp till 500 noder.
  - Bäddade in byggfri HTML5 Canvas + CSS + ES-moduler (`ui/index.html`, `styles.css`, `app.js`, `canvas.js`, `canvas_draw.js`, `panel.js`, `prompt.js`) direkt i `nordarch.exe` via `include_str!` (0 Node.js, 0 externa nätresurser). När `--root` anges utan `--layout` är `layout_write_path = None` så målmappen förblir 100 % skrivskyddad.
  - Verifierade allt interaktivt via `scripts/test_ui_e2e.py` (headless Edge CDP mot `1440×800`, 6 riktiga skärmdumpar + 500-noders FPS-/Ctrl+K-prov).

- **D6 (2026-12-17) — Prestandaoptimering för `< 50 ms` CLI på 142 Rust-filer & `<= 500 ms` UI-boot i Etapp 5:**
  - Go/No-Go-provet avslöjade två skarpa gränsträffar på verkliga data: `NordPillar` `focus` låg på `50,16 ms` median och kall UI-laddning via 7 separata HTTP-anrop tog `> 700 ms`.
  - Åtgärdade grundorsakerna utan avkall på kraven: `globset::GlobSet` (DFA-matchning) i `BlockMatcher`, kompakt JSON för `.nordarch/observed.json` (`write_observed_cache_atomic`), snabbretur före `BTreeSet`-allokering i `record_import_and_reexports` när målfil saknar re-exporter, `[profile.release]` (`lto = "thin"`, `codegen-units = 1`), samt 4 server-trådar + `<link rel="modulepreload">` + inlinad `#nordarch-boot`-JSON + synkron första Canvas-ritning i `local_server`/`ui`.
  - Resultat: `NordPillar` CLI sjönk till `38,16–41,12 ms` (`< 50 ms`), UI median första bildruta blev `260,7 ms` (`NorthImprove`) och `370,4 ms` (`NordPillar`), tokenbesparingen uppmättes till `99,9 %` (`NorthImprove`) och `99,7 %` (`NordPillar`), och `0` filer ändrades i målmapparna. Intra-crate `pub use`-länkar via egen föräldermodul (`lib.rs`) renades även över klossgränser så `NordPillar` ger `0` falska `lib.rs`-cirklar, och 1-zonslagerrader breddas till `1×N` upp till 6 kolumner för läsbarhet vid `1440×800`.

- **D7 (2026-12-17) — Formellt GO på Fas 1 & konkret Fas 2-plan (inkl. SV/EN, dokumentindex och `nordarch init`):**
  - Samtliga 6 kriterier i `docs/onepage/ONEPAGE_04_FAS1_GO_NOGO.md` är nu uppfyllda och godkända, inklusive produktägarens live-granskning i `nordarch ui` där verkliga cirkelberoenden och arkitekturvärde syntes direkt.
  - Fas 2 utökas med **tvåspråkighet (`SV / EN`)** i UI, CLI och AI-uppdrag, ett lättviktigt **dokumentindex** kopplat till projekt och byggklossar (utan att rita dokument på själva Stadsplanen) samt **`nordarch init`** + återanvändbar agent-/hook-mall så 99 %-tokenbesparingen aktiveras från minut 1 i alla projekt.
  - 3:1-städrytmen (nu `2 / 3`) kör 1 kort städrunda direkt efter Etapp 6 (`3 / 3`).

- **D8 (2026-12-17) — Etapp 6: Färgblind-säkert tema (Okabe–Ito), status-/problemsymboler, dokumentindex, `init` & SV/EN:**
  - Lade till `nordarch init` (`src/analyzer_init.rs` + `src/storage_docs.rs`) som dry-run som standard (`--write` + `--force` för atomisk skrivning) med skiktad zon- och klosskarta över befintliga Python-/Rust-projekt (bevisat skrivskyddad mot `NorthImprove` och `NordPillar`).
  - Lade till lättviktigt dokumentindex (`docs[]` i `docs/arch.json`, rubrikskanning, `missing_doc`, sökbart i `find` & `Ctrl+K`, länkat på Klosskort & i AI-uppdrag) utan brus på själva Stadsplanen.
  - Implementerade full tvåspråkighet (`SV / EN` i `ui/i18n.js`, `prompt.js`, `--lang sv|en` i `agent_format_i18n.rs`, sparat i `arch.layout.json`), samt färgblind-säker Okabe–Ito-palett (`theme = "colorblind"` i `arch.layout.json`: blå/amber/magenta) kombinerad med distinkta statusformer (`✓` / `▲` / `✕` / `◇`), problemsymboler (`↺` cirkel, `⊘` beroende/fasad, `↕` lång fil, `⚠` övrigt) och streckade brottpilar med `✕`-bricka.
  - Skapade färdig AI-agentmall i `docs/AGENT_SETUP.md` och kopplade in NordArchs egna 6 kärndokument i `docs/arch.json`.

- **D9 (2026-12-17) — Etapp 7: Delad ren patch-motor, atomiska fillås, `rejected_paths`, förslag och skrivskyddat `--root`-UI:**
  - All förändring av `docs/arch.json` går 1:1 från både Agent-CLI (`src/main_write.rs`) och Människo-UI:ts lokala skriv-API (`src/local_server_api.rs` via acyklisk `src/local_server_http.rs`) genom en enda ren patch-motor (`src/analyzer_patch.rs`) och fillås + `.tmp` + `rename` (`src/storage_write.rs`).
  - Planerade klossar (`status = "planned"`) tillåter tom `paths`-lista i schemat medan aktiva/utgående klossar fortsatt kräver minst en giltig relativ sökväg.
  - Avslagen drift sparas i `rules.rejected_paths` och ger röd `rejected_drift`-träff i `nordarch check` om filen ligger kvar på disk; AI-agenter skriver endast till `.nordarch/proposals/<id>.json` (`ProposalSpec`) utan att någonsin mutera `docs/arch.json` direkt.
  - I skrivskyddat `--root`-läge inaktiveras alla skrivknappar i UI:t (`disabled`), alla muterande `POST /api/*`-anrop nekas med HTTP `403`, och 0 filer skapas eller ändras i målmappen.

- **D10 (2026-12-17) — Etapp 8: C#- och TypeScript/JavaScript-AST-skannrar samt `includes`-filsplit:**
  - Lade till `oxc_parser 0.163.0` (`oxc_allocator`, `oxc_ast`, `oxc_ast_visit`, `oxc_span`, MIT, ren Rust, 0 `cc`) i `src/scanner_ts.rs` + `src/analyzer_resolve_ts.rs` för `.ts/.tsx/.mts/.cts/.js/.jsx/.mjs/.cjs` (ESM, `import type`, barrels, CommonJS `require`, statisk dynamisk `import(...)`, `.js`->`.ts`-mappning och `@/`-alias). Dogfoodar nu även `ui/*.js` via `"javascript"` i `docs/arch.json`.
  - Implementerade ren Rust-AST-skanner & resolver för C# med 0 externa crates och 0 regex (`src/scanner_cs_lexer.rs`, `src/scanner_cs_refs.rs`, `src/scanner_cs.rs`, `src/analyzer_resolve_cs.rs`): sträng-/kommentar-/preprocessorsäker (`#if`/`#else`/`#endif`), `using var`/resurs vs `using Namespace;`, `global using`, `using static`, `using Alias = ...`, `partial class`, extension methods, testattribut (`[Fact]`/`[Test]`/`[TestClass]`/`[TestFixture]`), UTF-8 `åäö` och röd `parse_error` vid syntaxfel.
  - Införde rekursiv och diamantsäker `includes`-sammanslagning i `src/schema.rs` + `src/storage_includes.rs` (med `canonicalize_or_abs` och fragmentsägarskap i `mutate_arch_atomic_in_root` så atomiska skrivningar aldrig duplicerar fragmentinnehåll), samt `nordarch init` för C# och TS/JS. Verifierat på 400 blandade filer (250 `.cs` + 150 `.ts/.tsx`) över 5 `includes`-filer på `11.63–12.94 ms` varm CLI-median.

- **D11 (2026-12-17) — Etapp 9: Övriga 3 One-Page-linser, `flow`/`matrix`/`diff`-CLI, Git-spöklager, 4 färgteman & `NorthImprove`-svitkoppling:**
  - Lade till `nordarch flow [id]`, `nordarch matrix [id|kloss] [--gaps]` (med bevarad `matrix set`) och skrivskyddad `nordarch diff [--base <ref>] [--strict]` (`src/analyzer_lenses.rs`, `src/analyzer_diff.rs`, `src/agent_format_lenses.rs`, `src/storage_git.rs`). Alla 8 ordinarie CLI-frågor går under `< 15 ms` (`flow` `12.35 ms`, `matrix --gaps` `13.49 ms`), medan skrivskyddad `git cat-file --batch`-diff utan extra cachefil tar `~192 ms` på Windows p.g.a. `git.exe`-processstart.
  - Implementerade de övriga 3 One-Page-linserna (**Flöden**, **Kantfall**, **Byggklossar**) med SV/EN och atomisk kantfallsredigering i `ui/lenses.js` + `ui/i18n_lenses.js`, samt 4 fullständiga färgteman (`default`, `dark`, `high_contrast`, `colorblind`) i `ui/styles.css` + `ui/canvas_theme.js` (med `#btn-theme` bevarad för 1-klicks `default ↔ colorblind`).
  - Lade till skrivskyddat Git-spöklager (`GET /api/diff?base=<ref>`, `nordarch ui --base <ref>`, streckade `−`-spökpilar till/från borttagna spökklossar utan överlapp, `+`/`Δ`/`+✕`-brickor och Före/Efter-röntgen i sidopanelen) samt dokumenterade den 100 % löskopplade `NorthImprove`-svitkopplingen i `docs/NORTHIMPROVE_SUITE.md`.

- **D12 (2026-12-17) — Etapp 10: NordCivil-skärpning med `.csproj`-scope, flerdels-`partial` & Avalonia `.axaml`-skanner:**
  - Utökade `scanner_cs`-klossen utan nya tredjepartsberoenden (`src/scanner_cs_proj.rs` + `src/scanner_cs_axaml.rs`): parsar `<Using Include/Remove/Static/Alias />` direkt ur `.csproj` och kopplar C#-filer till närmaste ovanliggande `.csproj`-mapp (`cs_proj` + `OBSERVED_SCANNER_VERSION = 5`) i både vanlig skanning, `init` och `load_git_baseline`.
  - Avgränsade `global using` per `.csproj`-projekt i `src/analyzer_resolve_cs.rs` så syskonprojekt aldrig läcker in i varandra och undermappar (t.ex. `Common/GlobalUsings.cs`) täcker hela sitt projekt utan att skapa falska pilar från filer som inte använder namnrymden eller dess `cs_static_member`.
  - Skyddade flerdels `partial class` (4–9+ filer) i samma kloss mot falska cirkelkanter (`cs_partial`), prioriterade `.axaml.cs` efter `.cs` vid huvudfilsval och expanderade `compute_impact` (`src/analyzer_path.rs`) över klassens samtliga `partial`-filer utan att spamma syskonfilerna.
  - Lade till deterministisk Avalonia `.axaml`-skanner (`x:Class`, `x:DataType`, `DataType`, `{x:Type}`, `{x:Static}`, `xmlns:` med `using:`/`clr-namespace:`) samt `nordarch init`-stöd så Avalonia-vyer, `.axaml.cs` och ViewModels syns på kartan med `0` falska cirklar.

- **D13 (2026-12-17) — Etapp 11: Kontraktskort i 4 språk, `nordarch api` & smartare AI-uppdrag:**
  - Aktiverade `proc-macro2` `span-locations` (`0` nya crates i `Cargo.lock`) och samlade delad radindex-/signatur-/kommentarsnormalisering i `src/schema_contracts.rs` (`OBSERVED_SCANNER_VERSION = 6`) för att undvika dubbelkod mellan Python-, Rust-, C#- och TS/JS-skannrarna.
  - Extraherar deterministiskt publika funktioner, klasser, structar, interfaces, traits, enums, records, typer, konstanter och medlemmar (metoder, egenskaper, fält) med 1-baserade radnummer och valfri första doc-rad, exklusive privat kod och testkod (`#[cfg(test)]`, `[Fact]`/`[Test]`).
  - Lade till riktat kommando `nordarch api <kloss|fil>` (`src/analyzer_api.rs`, `format_api` i `src/agent_format_lenses.rs`) med `--max-tokens`, `--json`, `--lang sv|en` och skrivskyddad `--root`, medan `nordarch focus` och Stadsplanen hålls rena.
  - Byggde latladdad `GET /api/contracts?target=<id>&neighbors=1` och Klosskortets Kontraktsflik (`ui/contracts.js`), samt smartare *"Kopiera AI-uppdrag"* med valfri kryssruta för grannkloss-kontrakt, röda/gula kantfall från matriserna och obligatorisk läsregel före redigering.

- **D14 (2026-12-17) — Etapp 12: Symbol-referenser, mjuka kvalitetstips, pausbart Live-UI & säker `fil:rad`-öppning:**
  - Utökade de 4 språkskannrarna och `.axaml`-läsaren (`OBSERVED_SCANNER_VERSION = 7`, `0` nya crates) med deterministiskt sorterade `refs`-identifierare (exkl. `#[cfg(test)]`), så `nordarch refs <symbol>` och `GET /api/refs` hittar tvärfilsreferenser via faktiska `FileEdge`-importkanter och re-exportkedjor (med intra-kloss `same_block` strikt avgränsad till C#/Avalonia `.axaml` för 0 falska träffar i TS/Python/Rust).
  - Införde två mjuka tips utan skräp: `possible_duplicate` i `check` ges alltid `Severity::Yellow` (aldrig `Red` under `--strict`), undantar `ContractKind::Const`, korta/generiska namn samt re-exporter, och respekterar `rules.allow_duplicate_symbols` (även via `includes`); `possibly_unused` visas bara i `api`/Kontraktsfliken och undantar fasader, startpunkter, `block.symbols` och Avalonia `.axaml`.
  - Byggde skrivskyddad metadata-polling (`GET /api/fingerprint`, FNV-1a i `src/storage_fingerprint.rs`) + pausbar `ui/live.js` (`#btn-live`, bevarad zoom/pan-kamera, språk/tema och öppen referenslista) samt `POST /api/open` (`src/local_server_open.rs`) med Origin-, `is_safe_rel_path`- och `canonicalize`-rotlås + 1-klicks `fil:rad`-kopiering.

- **D15 (2026-12-17) — 3:1-städrunda & projekt-audit efter Fas 3 (Etapp 10–12):**
  - Genomförde full städrunda utan nya funktioner och nollställde 3:1-räknaren till `0 / 3` inför Fas 4:
    1. Slimmade alla filer över 515 rader till trygg marginal (`<= 506` rader i hela `src/`, `ui/`, `tests/`, `scripts/`): bröt ut `src/scanner_cs_preproc.rs`, `src/analyzer_init_blocks.rs`, `src/analyzer_tips.rs`, `tests/proposal_ops_tests.rs`, `ui/panel_views.js`, `ui/prefs.js` samt delad E2E-testram `scripts/ui_e2e_harness.py`.
    2. Förindexerade inkommande kanter (`edges_by_target`) i `analyzer_tips::compute_usages_context` och `analyzer_refs::compute_refs_report` för snabbare symbolanropskoll utan linjär omskanning, samt synkade Live-UI-fingeravtryck vid layoutsparning (`onLayoutPersisted` + `fitAll()` efter skapande mutationer).
    3. Rensade `6` oanvända JS-exporter och `7` oanvända SV/EN i18n-nycklar (`0` `possibly_unused` i både Rust och UI), samt skärpte dynamisk `"pure"`-zonvakt och automatiskt SV/EN i18n-nyckel-/platshållartest i `tests/architecture_guard_tests.rs`.

- **D16 (2026-12-17) — Etapp 13 + Etapp 14 (Fas 4.1–4.2): Vardagsstart, Färgteman, `.sln`, `nordarch brief`, Testkoppling & Cirkelklipp:**
  - Lade till `scripts/install.ps1` (1-klicks `PATH` på `D:\.cargo\bin`, `-DryRun`-verifierad) samt 1-kommandos `nordarch setup` (`src/analyzer_setup.rs`, `src/storage_setup.rs`, `src/agent_format_setup.rs`) med idempotent markerat `AGENTS.md`-block (`<!-- nordarch:setup:start/end -->`) och stopp-hook.
  - Utökade C#-skanningen utan nya crates (`src/scanner_cs_sln.rs`, `ProjectReference` i `src/scanner_cs_proj.rs`, `attach_solutions` i `src/analyzer_layout.rs`) och lade till projektväxlare (`/api/projects`, `/api/prefs`, `/api/projects/switch` med same-origin-lås och bevarat skrivskydd) samt användarsparat temaval (`NORDARCH_PREFS_PATH` / bredvid binären, prioriterat före äldre projektlayout).
  - Uppgraderade UI:t till 7 färgteman med **Obsidian Charcoal** (`dark`) som förvalt standardtema, *Nordic Pine & Brass*, *Nordic Slate*, *Nordic Blueprint*, *Nordic Paper* (`default`), *Högkontrast* och *Färgblind* (delad `normalizeTheme` i `ui/i18n.js`) samt lugna klossramar för gröna klossar.
  - Införde 1-anrops AI-brief (`nordarch brief <kloss|fil>`), deterministisk 4-signals testkoppling (`ObservedTestFile` + `OBSERVED_SCANNER_VERSION = 8`, kopplad i `brief`, `focus` och Klosskort) och *"Billigast att klippa cirkel"* (`compute_cycle_cuts`, budgeterad i `format_check_with_cuts` inkl. `--json`, i `brief` och i Klosskort).

- **D17 (2026-12-17) — Etapp 15 + Etapp 16 (Fas 4.3–4.4): Morgonfacket, Kloss-lärdomar, Dokumenthälsa, Hälsotrend & PNG/SVG-export:**
  - Utökade `.nordarch/proposals/` och UI:ts **Morgonfack** (`Inkorg N`) med `allow_duplicate` och `learning_add` (`nordarch proposal add allow-dup|learning`, atomisk 1-klicks godkänn/avslå i UI och CLI, inaktiverat med HTTP `403` i skrivskyddat `--root`-läge).
  - Införde kloss-lärdomar som vanliga lokala `.md`-filer (`docs/learnings/<kloss>.md`, Obsidian-vänliga, idempotent UTF-8-tillägg i `src/storage_learnings.rs`, visade på Klosskortet och inmatade i `nordarch brief`) samt mjuka gula dokumenthälsotips (`orphan_doc`, `stale_doc_ref` i `src/analyzer_doc_health.rs` — alltid `Severity::Yellow`, aldrig `Red` även under `--strict`; `OBSERVED_SCANNER_VERSION = 9`).
  - Lade till helt skrivskyddad Git-hälsotrend (`nordarch trend [--limit N]`, `GET /api/trend`, `src/analyzer_trend.rs`, `src/storage_trend.rs`, `src/agent_format_trend.rs` samt inline SVG-sparkline och commit-kort i `ui/export.js`) samt 1-klicks kartexport (`nordarch export --format svg`, `GET /api/export.svg`, `src/analyzer_svg.rs` med alla 7 teman samt PNG/SVG-knappar i toppbaren, 0 nya crates).

- **D18 (2026-12-17) — Avslutande 3:1-städrunda efter Fas 4 (Etapp 13–16):**
  - Genomförde ren 3:1-städrunda med 0 nya funktioner och nollställde 3:1-räknaren till `0 / 3` (hela Masterplanen Fas 1–4 klar):
    1. Slimmade de två största källfilerna till trygg 100-radersmarginal: flyttade atomisk skrivning, layout-I/O och `StorageError` från `src/storage.rs` (`535 -> 430` rader) till `src/storage_write.rs` (`275` rader, 0 `use super::`, 0 filcirklar), samt bröt ut `Observed*`/`ScanResult`/`ScanError` från `src/schema_types.rs` (`523 -> 345` rader) till `src/schema_observed.rs` (`180` rader, oförändrat publikt API i `src/schema.rs`). Samtliga `src/*.rs` nu `<= 500` rader och samtliga `136` egna filer `<= 506` rader.
    2. Privatiserade 5 interna konstanter i `src/analyzer_setup.rs`, vilket nollade `possibly_unused` till **0 i samtliga 11 byggklossar** (både Rust och UI).
    3. Lade till kanoniskt rotlås (`ensure_within_project_root`) i `src/storage_learnings.rs` mot symlink-flykt utanför projektroten.

- **D19 (2026-12-18) — Etapp 19A: Dag 1-stöd i `nordarch trend` & rubriksäker `brief`-budgetering:**
  - Utökade `collect_git_trend_points` (`src/storage_trend.rs` + acyklisk intern `load_git_snapshot_for_spec` i `src/storage_git.rs`) så `nordarch trend` och `/api/trend` faller tillbaka skrivskyddat på angiven lokal eller extern `--arch`-fil mot Git-historiken när `0` av de senaste `N` commitsen innehåller `docs/arch.json` (bevarar exakt historiskt beteende så snart minst en commit har `docs/arch.json`).
  - Gjorde `format_brief` (`src/agent_format_brief.rs` via delad `append_fitting_trailer` i `src/agent_format.rs`) rubriksäker och balanserad: nakna sektionsrubriker (`MATRIS`/`KONTRAKT`/`GRANNAR`) lämnas aldrig direkt före `... (+N fler)`, och standardbudgeten (`480` tokens) rymmer nu både `MATRIS` och `KONTRAKT` även på stora klossar som `analyzer`.

- **D20 (2026-12-18) — Etapp 19B: Alltid-synlig projektväxlare med modal, workspace-tester, smartare `init` & snabbare UI-start:**
  - Gjorde projektväxlaren solklar i `ui/index.html` + `ui/prefs.js` (`#select-project` alltid synlig bredvid `NORDARCH` + knappen `#btn-open-project` och modal för kända syskonmappar eller valfri mapp), medan `src/local_server_projects.rs` deterministiskt upptäcker syskonprojekt med `docs/arch.json` och bevarar skrivskydd & temaval vid byte.
  - Utökade testskanningen i `src/storage_scan.rs` + `src/analyzer_tests_map.rs` till att även täcka `crates/*/tests/`, `packages/*/tests/`, `src/*/tests/` och syskon-`tests/` med `<crate>/<modul>`-matchning utan falska träffar.
  - Lade till deterministisk fixpunktsloop i `src/analyzer_init.rs` + utökad gränssnittslista i `src/analyzer_init_blocks.rs` så `cli`, `dashboard` m.fl. i platta paket flyttas till `interface` när alla anropare ligger i `interface` (`0` nya zonbrott).
  - Halverade dubbel-skanningen vid kall UI-start via engångs `initial_boot` i `src/local_server.rs` (invaliderad på muterande `POST`) samt städade `src/storage_trend.rs` med delad `evaluate_trend_point` och engångsuppslag av `repo_prefix`.

- **D21 (2026-12-18) — Vardagsvänlig skrivbordsapp, 1-klicks förhandsvisning, polyglot-gruppering & avslutande 3:1-städning (Etapp 17–18C + 20):**
  - Lade till skrivskyddad mapputforskare (`/api/projects/browse`, `ui/project_modal.js`) och 1-klicks skrivskyddad in-memory förhandsvisning utan `docs/arch.json` (vid både UI-start i ny mapp och projektbyte via utforskaren, med `0` skrivna filer i målmappen), samt användarval av standardwebbläsare (`UserPrefsSpec.browser` i `src/local_server_browser.rs`, välkomstdialog vid första riktiga starten).
  - Lade till terminalfri Windows-startare (`src/main_app.rs` → `nordarch-app.exe` via `[[bin]]` i `Cargo.toml` med omsättnings-säker `/api/bye` 3 s efter stängt webbläsarfönster) och uppdaterade `scripts/install.ps1` (samt valfri `-CreateShortcut`).
  - Rättade polyglot-gruppering i `src/analyzer_init_blocks.rs` till tre-stegs pipeline (`Rust crates` → `C#/.csproj` inkl. `apps/*/src/*` & `tools/*` → övriga filer) med exakt tokenmatchning för ingångsklossar (`has_entry_token`) och `facade: None` för C#-projekt (`1 687 → 30` klossar och `5 389 → 0` falska `facade_bypass` på `NordCivil`).
  - Införde `SymbolRefIndex` (`src/analyzer_refs.rs`) i `compute_refs_report`, `UsagesContext` (`src/analyzer_tips.rs`) och delad kontext i `compute_block_contracts_bundle` (`src/analyzer_api.rs`) samt genomförde avslutande 3:1-städning och dubbelgranskning (`0 / 3`).

- **D22 (2026-12-18) — 1-klicks projektaktivering & interaktiv teckenförklaring:**
  - Lade till `GET/POST /api/projects/setup` (`src/local_server_setup.rs`) + knappen `✦ Aktivera projekt` med förhandsgranskning av exakt skapade filer och hård `--root`-spärr, samt `? Teckenförklaring` (`ui/panel_views.js`) som förklarar statussymboler och listar alla 2-bokstavskoder i projektet.

- **D23 (2026-12-18) — Borttagning & återställning av cirkelflaggor (`rules.ignored_cycles`):**
  - Lade till `POST /api/cycle/ignore` och `apply_ignored_cycle_toggle` med kanonisk cykelnyckel (`schema_types::normalize_cycle_key`) så falska eller accepterade cirklar kan avfärdas med ett klick i UI och återställas under *Borttagna cirkelflaggor*.

- **D24 (2026-12-18) — Etapp 20: Rent Rust-stöd för SQL (SQLite 3 & PostgreSQL) + C# databas- & injektionsvakt:**
  - Skapade eget analysblock `scanner_sql` (`src/scanner_sql.rs`, `src/scanner_sql_lexer.rs`, `0` nya crates) + `src/scanner_cs_sql.rs` + `src/analyzer_resolve_sql.rs`, höjde `OBSERVED_SCANNER_VERSION = 10` och lade till `Table`/`View`/`Trigger`/`Index` i `ContractKind`.
  - Ger automatiska tabellkontrakt, migrerings- och FK-beroenden, korskoppling `C# -> .sql`, `unsafe_sql`-vakt mot stränginterpolering/`+`/`string.Format` i SQL (godkänner parametriserade `@param`/`$1` och konstanta literal-rader) samt `rules.sql_allowed_tags` (`sql_boundary`-vakt som håller all SQL/databas åtkomlig enbart i godkänt lagringslager).

- **D25 (2026-12-19) — Etapp 21 (Fas 6.1): Samlad Städ- & Död-kod-koll (`cleanup`) & `rules.allow_unused`:**
  - Lade in Fas 6 (Etapp 21–23: Städkoll, Klickbara pilar, Ändringshetta & dolda Git-kopplingar) i `docs/MASTERPLAN.md` och implementerade Etapp 21 utan nya tredjepartspaket och alltid som mjuka tips (exit 0, 0 falska röda fel).
  - Ny ren analysmodul `src/analyzer_cleanup.rs` samlar troligen oanvända filer, troligen oanvända publika symboler (deduplicerade mot redan flaggade oanvända filer) och utgående (`deprecated`) klossar (`ready_to_delete` när 0 anropare återstår), med undantag för fasader, startpunkter (inkl. `fn main`), tester, `.sql`, `.axaml`, `.html`/`.css` och `planned`-klossar.
  - Införde `rules.allow_unused` (relativ filsökväg, `kloss::symbol` eller global symbol, inkl. `includes`-fragmentägarskap via `IncludeOwnershipMaps`) synkat i både `nordarch cleanup`, `nordarch api` (`ContractUsageStatus::Allowed`) och UI:ts Kontraktsflik, plus atomisk `nordarch cleanup allow|restore`, `GET /api/cleanup`, `POST /api/cleanup/allow` (HTTP `403` i skrivskyddat `--root`-läge) och ny `ui/cleanup.js`-panel med 1-klicks **Kopiera städuppdrag till AI**.

- **D26 (2026-12-19) — Etapp 22 (Fas 6.2): Klickbara pilar (`nordarch why` & `GET /api/edge`):**
  - Ny ren analysmodul `src/analyzer_edge_why.rs` återanvänder `collect_referenced_symbols` från `analyzer_cycle_cut.rs` samt regelkontrollerna (`check_zone_dep`, `check_forbid_tag_deps`, `check_facade_bypass`) för att exakt förklara varje pil `A -> B` med filkopplingar, re-exportkedjor, symboler (`kind` + radnummer i målfil), regelbrott och cirkelstatus.
  - Exponerat via `nordarch why <A> <B>` (`--json`, `--max-tokens`, `SV/EN`), skrivskyddad `GET /api/edge?from=<A>&to=<B>`, Bezier-träffyta i `ui/canvas.js`/`canvas_draw.js` (med klossar och zon-headers alltid prioriterade före pilar samt mjuk dimning av orelaterade klossar/pilar) och ny `ui/edge_inspector.js`-panel med 1-klicks **"Kopiera AI-uppdrag: Kapa denna koppling"**.
  - Noll nya tredjepartspaket och 0 oanvända JS-exporter (`nordarch cleanup` fortsatt `0/0/0`). 3:1-räknaren når `3 / 3` → följs av en kort 3:1-städrunda (bl.a. `ui/app.js` och `src/analyzer_patch.rs`) före Etapp 23.

- **D27 (2026-12-19) — 3:1-städrunda efter Etapp 20–22 (0 nya funktioner, `3 / 3 → 0 / 3`):**
  - Delade `src/analyzer_patch.rs` acykliskt i `src/analyzer_patch.rs` (block/drift/förslag) och `src/analyzer_patch_rules.rs` (matris/undantag/cirkel/lärdomar, 0 `use super::analyzer_patch`, oförändrat publikt API i `src/analyzer.rs`).
  - Bröt ut `ui/app_events.js` (`closeOverlayPanels`, `createPanelHandlers`, `bindAppEvents`, 0 cirkelimporter tillbaka till `ui/app.js`) och tog bort 6 upprepade panelstängningsblock i UI.
  - Återställde `nordarch check --strict` till `0 red · 0 yellow` med bred marginal under 600-radersgränsen inför Etapp 23.

- **D28 (2026-12-19) — Etapp 23 (Fas 6.3): Ändringshetta & dolda Git-kopplingar (`nordarch heat` & `GET /api/heat`):**
  - Ny ren analysmodul `src/analyzer_heat.rs` beräknar ändringshetta per byggkloss (`commits`, `churn_lines`, `heat_pct`, `heat_level`, `hot_files`) och dolda Git-kopplingar utan direkt kodpil (`shared_commits`, `confidence_pct`, `jaccard_pct`, toppfiler på båda sidor), exkluderar masscommits (`> 8` klossar eller `> 50` filer) från samändringsberäkningen (`skipped_bulk_commits`) och ger identisk utdata oavsett commit-ordning.
  - Ny skrivskyddad Git-läsare `src/storage_heat.rs` återanvänder `resolve_repo_prefix_and_verify`, `run_git_bytes` och `strip_prefix_ci` ur `src/storage_git.rs` med `-c core.quotepath=false --no-merges --no-renames --numstat`, filtrerar bort testfiler/`IGNORED_DIRS` och hanterar icke-Git-mappar mjukt (`available: false`).
  - Ny kompakt `src/agent_format_heat.rs` (`SV/EN`, `--json`, hårt `--max-tokens`-tak), `nordarch heat [--days 30|90] [--min-commits N] [--zone Z]`, `GET /api/heat` samt valbar UI-värmelins (`ui/canvas_heat.js`, `ui/heat.js`, `ui/i18n_heat.js`) med 30d/90d-väljare, dubbelriktade streckade bågar för dolda kopplingar, färgblind-säker värmepalett för alla 7 teman och 1-klicks **"Kopiera AI-uppdrag: Undersök dold koppling"**.
  - Noll nya tredjepartspaket. 3:1-räknare → `1 / 3`.
  - **Paritetssynk (2026-12-19):** Uppdaterade de externa `NorthImprove`-testfixturerna (`tests/scanner_py_tests.rs`, `tests/traps_real_repos_tests.rs`) mot nya moduler som tillkommit i `D:\Projects\NorthImprove` (`handoff_model`, `handoff`, `image_codec`, `eyes`, `incidents`, borttagen `trace`-import i `runner.py`) med bibehållen `--strict`-baslinje och alla 3 fällor oförändrade.




