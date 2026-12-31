# NordArch — Masterplan

> **Status:** **NordArch `2.0.0` leveransklar** (Fas 1–7 + NordArch 2.0: commit-cache, portfölj, AI-räls, simulering & lugnt 3-läges UI)  
> **Röd tråd:** Två gränssnitt mot en enda deterministisk sanning (`docs/arch.json`) — en 10-sekunders Fast Stadsplan för människan utan hårboll, och ett blixtsnabbt Agent-CLI (`< 50 ms`, 0 fasta tokens) som både bygger och vaktar ren arkitektur från minut 1.

---

## 1. Vision & slutmål
- **Syfte:** Lösa de 5 fällorna som dödar arkitekturverktyg: dubbel bokföring, hårbollsgrafer, manuell pill-layout som pajar, ytliga regex-skannrar med falska cirklar, samt verktyg utan "tänder" i vardagens tester, hooks och AI-flöden.
- **Svit-principen:** `NordArch` (fristående repo `D:\Projects\NordArch`) och `NorthImprove` importerar aldrig varandra i kod. Det enda som binder ihop dem är det öppna filkontraktet `docs/arch.json`.
- **Slutmål:** Fungerar dagligt från minut 1 i alla nya och befintliga projekt (Python, Rust och framöver fler språk), skär ner AI:ns arkitekturfrågor med **75–85 %+ tokens** och ger människan full överblick över 20–500 filer på **≤ 10 sekunder**.

---

## 2. Produktägarens smakprofil & hård Nej-lista
- **Gillar / Sträva efter:**
  - **10-sekundersblick utan kodredigerare:** Tydliga kvarter i lagerordning, kompakt 2D-rutnät, delad Grundplatta med diskreta port-märken och transitiv reduktion som städar bort omvägar.
  - **Omedelbar reaktion:** `< 50 ms` i Agent-CLI, `<= 500 ms` till synlig karta, `>= 60 FPS` vid zoom/pan/`Ctrl+K`.
  - **En uppgift per vy:** En lins i taget, `Ctrl+K`-strålkastare och 1-klicks **"Bara problem"**.
  - **Verktyg med tänder:** Samma motor driver både skärmen, CLI:t, testerna och Git-/kvalitetshooks.
- **Ogillar / Hård Nej-lista (ALDRIG i NordArch):**
  - **ALDRIG** en ritapp/whiteboard (ingen frihandspil-dragning eller manuella klisterlappar).
  - **ALDRIG** en kodredigerare eller IDE.
  - **ALDRIG** en platt "visa alla 500 filer samtidigt"-hårboll.
  - **ALDRIG** molntjänst, databas, binär inlåsning, Electron eller Chromium-klump.
  - **ALDRIG** AI-gissningar i kärnan (skanning, regelkontroll och layout är 100 % deterministiska) och aldrig MCP-tokentull i standardflödet.

---

## 3. Ögon & Måttband (Fas 1 Go/No-Go-facit)
*(Detaljer i [ONEPAGE_04_FAS1_GO_NOGO.md](onepage/ONEPAGE_04_FAS1_GO_NOGO.md). Alla 6 kriterier krävs för **GO**.)*

- **Ögon (visuellt & verkligt utfall):**
  - Skärmdumpar av `nordarch ui` (Fast Stadsplan, `Ctrl+K`-strålkastare, *"Bara problem"*, Klosskort & *"Kopiera AI-uppdrag"*) öppnade via `read_file`.
  - **Mänsklig 10-sekundersblick:** Produktägaren pekar på **≤ 10 s** (utan kodredigerare) ut zoner, flödesriktning, 2 största nav och sprängradie på både `NorthImprove` och `NordPillar`.
  - Verkliga körutdata från `nordarch check / overview / find / focus / impact / path`.
- **Måttband (hårda facit):**
  1. **Tokenbesparing (Q1–Q3):** **≥ 75 % färre indata-tokens** på `NorthImprove` och **≥ 85 % färre** på `NordPillar` vid 100 % identisk faktakorrekthet.
  2. **100 % facit-träff (`NorthImprove`):** Fångar 100 % av `tests/test_architecture.py` + 3 injicerade fällor (sidovärldsbrott, cirkel, fasadbrott & re-export-kedja) i isolerade tempkopior — 0 falska grönflaggor.
  3. **Skarp Rust-skanning (`NordPillar`, ~145 `.rs`-filer):** **0 falska cirklar** från `#[cfg(test)]` och korrekt spårning av `pub use`-omexporter utan krasch.
  4. **Fart:** Agent-CLI **< 50 ms** på båda projekten; synlig `NordPillar`-karta **≤ 500 ms**.
  5. **Skala & ren layout:** **≥ 60 FPS** zoom/pan/`Ctrl+K` och **0 överlappande rutor** på syntetisk 500-nodersfil.
- **Skyddade facit- och referensvägar:**
  - `tests/`, `scripts/verify-release.ps1`, `.agents/hooks/`.
  - Strikta skrivskyddade syskonprojekt: externa referens- och produktionsprojekt (får aldrig röras), `D:\Projects\NorthImprove`, `D:\Projects\NordPillar`, `D:\Projects\_ProjektMall`, `D:\Projects\_Ideer`.

---

## 4. Etappplan

### Fas 1 — Minsta skarpa prototyp & Go/No-Go-prov
*(Byggs etappvis med rött test först, låsta godkännandekrav, dubbel oberoende granskning + grönt `verify-release.ps1` + egen commit per etapp.)*

1. **Etapp 1 — Datakontrakt, skrivskyddad lagring & licenslås (`schema`, `storage`)**
   - Initiera Cargo-projekt (`D:\.cargo`), verifiera samtliga crates + transitiva licenser i `THIRD_PARTY_NOTICES.md`, lägg röda tester först, bygg deterministisk parser/modell för `docs/arch.json` + skrivskyddad filinsamling (`--root`/`--arch`), och aktivera `verify-release.ps1` + `kvalitet-och-stop.ps1` med Rust-testerna.
2. **Etapp 2 — Exakta AST-skannrar (`scanner_py`, `scanner_rs`)**
   - Bygg ren Rust-AST-skanning med `rustpython-parser` (Python) och `syn` (Rust inkl. `pub use` och `#[cfg(test)]`-filtrering), verifierad med elaka enhetstester och skrivskyddad testkörning mot `NorthImprove` och `NordPillar`.
3. **Etapp 3 — Regelmotor, analys & Agent-CLI (`analyzer`, `agent_format`, `main`)**
   - Implementera filgraf, DFS-cirkelkedjor, zon-/fasad-/taggregler (`forbid_tag_deps`), transitiv reduktion, sprängradie (`impact`) samt de 6 Fas 1-kommandona (`check [--strict]`, `overview`, `find`, `focus`, `impact`, `path`) under `< 50 ms` och `--max-tokens`. Koppla in `nordarch check --strict` på NordArch självt i `verify-release.ps1`. *(3:1-städrunda efter Etapp 3!)*
4. **Etapp 4 — Lokal server & Fast Stadsplan-UI (`local_server`, `ui`)**
   - Bygg inbäddad `tiny_http`-server + byggfri HTML5 Canvas/CSS/ES-moduler i `msedge.exe --app`: Nivå 1–3 semantisk zoom, kvartersdragning (`arch.layout.json`), Grundplatta med port-märken, `Ctrl+K`-strålkastare, *"Bara problem"*, *"Dölj omvägar"* och 1-klicks **"Kopiera AI-uppdrag"** + klicktester & riktiga skärmdumpar.
5. **Etapp 5 — Det obarmhärtiga Go/No-Go-provet**
   - Kör alla 3 token-duellfrågorna, de 3 injicerade fällorna (i isolerade tempkopior), `NordPillar`-skanningen, 500-noders stresstest och produktägarens 10-sekundersblick. Utfall avgör **GO** till Fas 2 eller omtag.

### Fas 2 — Dagligt superverktyg, tvåspråkighet & storskalighet
*(Startar efter **GO (6/6)** på Fas 1. 3:1-städrunda körs direkt efter Etapp 6 när räknaren når `3 / 3`.)*

6. **Etapp 6 (Fas 2.1) — 1-sekunds uppstart (`init`), Dokumentindex & Engelska (`SV / EN`)**
   - `nordarch init` för automatisk startkarta, lättviktigt dokumentindex (`docs` i `docs/arch.json`, sökbart i `find` + `Ctrl+K`, visat på Klosskortet och med i AI-uppdrag, trasig-länk-varning i `check` — aldrig som brus på Stadsplanen), central språkväxlare `SV / EN` i UI + `--lang sv|en` i CLI/AI-uppdrag samt färdig agent-/hook-mall. *(3:1-städrunda körs direkt efter Etapp 6 när räknaren når `3 / 3`!)*
7. **Etapp 7 (Fas 2.2) — Skrivande atomiska snabbknappar & CLI**
   - Atomiska `block add/update`, `drift approve/reject`, `matrix set` och `proposal add` i CLI + de 3 skrivande snabbknapparna i sidopanelen (inaktiverade i skrivskyddat `--root`-läge).
8. **Etapp 8 (Fas 2.3) — Fler språkskannrar & storskaliga projekt (storskaliga C#-/.NET-projekt)**
   - Exakta AST-skannrar för C# och TypeScript/JavaScript (ren Rust, endast MIT/Apache-2.0/BSD/ISC-crates) + `includes`-filsplit i `docs/arch.json` för 200–500+ filer under `< 50 ms`.
9. **Etapp 9 (Fas 2.4) — Övriga 3 One-Page-linser, Git-spöklager & `NorthImprove`-svitkoppling**
   - *Flödespartitur*, *Kantfallsmatris* och *Byggkloss-katalog* (UI + `flow`/`matrix`-CLI), Git-worktree spöklager (Före/Efter-röntgen mot `main`), extra färgteman samt löskopplad svitintegration med `NorthImprove` via `docs/arch.json`.

### Fas 3 — C#/.NET-skärpning, Kontraktskort & levande sidoskärm
*(Körs i 3:1-rytm från `0 / 3` -> städrunda efter Etapp 12. Medvetet bortvalt som standard: ingen automatisk generering av tomma startkodfiler vid `+ Ny planerad kloss`, för att undvika tomma skal/skräpfiler. Inga specialkommentarer krävs i källkod.)*

10. **Etapp 10 (Fas 3.1) — C#/.NET-skärpning: C# `.csproj`, flerdels-`partial` & Avalonia `.axaml`**
    - `global using` per närmaste `.csproj`-mapp inkl. `<Using Include/Remove/Static/Alias />` direkt ur `.csproj` (0 läckage mellan syskonprojekt i samma lösning; inga falska pilar för ärvda oanvända global usings).
    - Skarp `partial`-hantering över 4–9 filer inkl. `<Typ>.axaml.cs` som huvudfil, 0 skencirklar mellan partial-syskon i samma klass och komplett sprängradie (`impact`) även när en delfil anges.
    - Lättviktig, 100 % deterministisk Avalonia `.axaml`-läsare (ren Rust, 0 nya crates) för `x:Class`, `x:DataType` och egna `xmlns:`-kontroller (`using:` / `clr-namespace:`) samt `nordarch init`-stöd.
11. **Etapp 11 (Fas 3.2) — Kontraktskort (publika signaturer & radnummer) och smartare AI-uppdrag**
    - Publika kontrakt i Python, Rust, C# och TS/JS i `.nordarch/observed.json` (namn, slag, radnummer, publik signatur inkl. klassers publika metoder och fält/egenskaper, samt valfri första kommentar-rad om vanlig dokumentation finns).
    - Riktat kommando `nordarch api <kloss|fil>` (`--max-tokens`, `--json`, `SV/EN`) + Kontraktsflik i Klosskortet (håller `focus` och Stadsplanen rena).
    - Smartare *"Kopiera AI-uppdrag"* med valfria grannkloss-kontrakt + röda/gula kantfall + obligatorisk regel att AI:n alltid ska läsa filerna den faktiskt ändrar.
12. **Etapp 12 (Fas 3.3) — Symbol-referenser, mjuka kvalitetstips, live-UI & 1-klicks `fil:rad`**
    - Symbol-nivå referenskoll (*"Vem använder klassen/funktionen X?"*).
    - Mjuka gula tips (aldrig falska röda fel): möjlig dubblett mellan klossar (med undantagslista i `arch.json`) samt troligen oanvänd publik symbol i `api`/Klosskort (med hänsyn till fasader, startpunkter och Avalonia `.axaml`).
    - Automatisk live-uppdatering i UI:t (pausbar polling med lättvikts-fingeravtryck) och 1-klicks kopiera `fil:rad` / öppna i editor. *(Följs av 3:1-städrunda när räknaren når `3 / 3`.)*

### Fas 4 — Vardag, AI-minne & Morgonfack
*(Körs i 3:1-rytm från `0 / 3` efter Fas 3-städrundan -> städrunda efter Etapp 15, följt av Etapp 16 sist i ordningen. Bevarar alla hårda nej-regler: ingen fri spindelvävsgraf, ingen inbyggd textredigerare och inga molnberoenden — alla lärdomar och dokument förblir vanliga lokala `.md`-filer som även kan öppnas i t.ex. Obsidian.)*

13. **Etapp 13 (Fas 4.1) — Vardagsstart (`PATH` & `nordarch setup`), Projektväxlare, C#-lösningar (`.sln`) & Färgteman**
    - 1-klicks installation av `nordarch.exe` på Windows `PATH` + `nordarch setup` (dry-run som standard, `--write` atomiskt) som på sekunder kopplar in `docs/arch.json`, NordArch-regeln i `AGENTS.md` och stopp-hook i valfritt projekt.
    - Projektväxlare i UI:t (snabbväxling mellan senaste/registrerade projekt mellan lokala projekt) samt `.sln`/multi-projekt-stöd så gränser och beroenden mellan delprojekt i samma C#-lösning syns tydligt.
    - Komplett färgpalett-lyft i UI:t med **Obsidian Charcoal** som förvalt Dark Mode-standardtema och samtliga 5 nya teman inbyggda (*Obsidian Charcoal*, *Nordic Pine & Brass*, *Nordic Slate*, *Nordic Blueprint* och ljust *Nordic Paper*) jämte högkontrast & färgblind-säkert läge, användarsparat temaval över projekt samt lugna klossramar så gula/röda problem sticker ut direkt.
14. **Etapp 14 (Fas 4.2) — 1-anrops AI-brief (`nordarch brief`), Testkoppling & *"Var klipper jag cirkeln billigast?"***
    - Riktat kommando `nordarch brief <kloss>` (`--max-tokens`, `--json`, `SV/EN`, `< 50 ms`) som fungerar som en deterministisk uppdrags-router och i ett enda anrop samlar klossens ansvar, grannkontrakt, kopplade dokument, kloss-lärdomar, öppna kantfall och relevanta tester.
    - Deterministisk testkoppling per byggkloss (visar vilka testfiler som täcker klossen på Klosskortet och i `brief`/`focus` så både människa och AI direkt vet vilka tester som hör till en ändring).
    - Smart cirkelhjälp (*"Klipp cirkeln billigast"*): rankar automatiskt den svagaste/enklaste pilen att bryta i varje röd cirkel (minst antal fil-/symbolreferenser) i både CLI och Klosskort.
15. **Etapp 15 (Fas 4.3) — Morgonfacket (Förslagskö i UI), Kloss-lärdomar & Dokumenthälsa**
    - Komplett **Inkorg / Morgonfack** i UI:t (`Inkorg (N)` i verktygsraden) över `.nordarch/proposals/` där AI-agenter lämnar förslag (nya filer, nya klossar, symbolundantag, kantfall och kloss-lärdomar) och människan godkänner eller avslår med 1 klick (inaktiverat i skrivskyddat `--root`-läge).
    - Kloss-lärdomar (korta, länkade minnesregler/beslut per byggkloss i vanliga lokala `.md`-filer) som byggs upp löpande via förslagskön ("Trädgårdsmästar"-flöde) utan att AI:n någonsin muterar `docs/arch.json` direkt.
    - Dokumenthälsa i `check` (mjuka gula tips, aldrig falska röda fel): varnar för föräldralösa dokument i `docs/` samt dokument som refererar till omdöpta eller borttagna klossar/symboler. *(Följs av 3:1-städrunda när räknaren når `3 / 3`.)*
16. **Etapp 16 (Fas 4.4 — sist i ordningen) — Hälsotrend över tid & 1-klicks kartexport (`PNG / SVG`)**
    - Lättviktig, deterministisk hälsotrend (utveckling över tid/Git-historik för cirklar, röda/gula fynd, långa filer och kopplingsgrad) i CLI och enkel tidslinje-vy för både människan och `NorthImprove`-loopen.
    - 1-klicks export av Stadsplanen till ren **PNG / SVG** (UI + CLI) för handover, dokumentation och snabb visning.

### Fas 5 — Utökade språk & lagringsregler (SQLite/PostgreSQL-sparformat)
17. **Etapp 20 (Fas 5.1) — Rent Rust-stöd för SQLite 3 & PostgreSQL + C# databas-/injektionsvakt**
    - Fristående `.sql`-skanner (`scanner_sql` + `analyzer_resolve_sql`) för tabeller, kolumner, vyer, index, triggers, funktioner, CTE:er, migreringar (`ALTER TABLE`) och FK-cirklar.
    - C#-analys för `Microsoft.Data.Sqlite`, `Npgsql` m.fl. samt inbäddad SQL med automatisk kant till SQL-schema, hård `unsafe_sql`-spärr (fångar interpolering `$"..."`, dynamisk `+`-sammanslagning och `string.Format`, godkänner `@param`/`$1`) och lagringsisoleringsregeln `sql_allowed_tags` (`[sql_boundary]`).

### Fas 6 — Städning, klickbar karta & ändringshetta
*(Körs i 3:1-rytm från `1 / 3` efter Etapp 20 -> städrunda efter Etapp 22 när räknaren når `3 / 3`. Noll bloat och noll falska röda larm — allt bygger direkt på NordArchs befintliga deterministiska kärna utan nya tredjepartspaket.)*

18. **Etapp 21 (Fas 6.1) — Samlad Städ- & Död-kod-koll (`cleanup`)**
    - Samlad deterministisk rapport över troligen oanvända filer, troligen oanvända publika symboler (deduplicerade mot oanvända filer) och utgående (`deprecated`) byggklossar (markerade som redo att radera när 0 anropare återstår), alltid som mjuka tips (exit 0).
    - `rules.allow_unused` (stödjer både filsökvägar, `kloss::symbol` och global symbol, samt `includes`-fragmentägarskap) synkat mellan `nordarch cleanup`, `nordarch api` och UI:ts Kontraktsflik, plus 1-klicks `Undanta` / `Återställ` och **"Kopiera städuppdrag till AI"** (SV/EN). *(3:1-räknare → `2 / 3`.)*
19. **Etapp 22 (Fas 6.2) — Klickbara pilar ("Varför finns kopplingen?")**
    - Klick direkt på en pil A → B på Stadsplanen visar exakt vilka filer och symboler som skapar beroendet samt 1-klicks **"Kopiera AI-uppdrag: Kapa denna koppling"**. *(3:1-räknare → `3 / 3`, följs av kort 3:1-städrunda.)*
20. **Etapp 23 (Fas 6.3) — Ändringshetta & dolda Git-kopplingar ("Ändras alltid ihop")**
    - Valbar Git-värmelins (30/90 dagar) på Stadsplanen samt temporal kopplingsanalys mellan byggklossar som ofta ändras tillsammans utan kodpil.
21. **D29 — Undantagna tredjeparts-/vendored sökvägar (`meta.exclude_paths`)**
    - Valfritt, bakåtkompatibelt glob-fält i `docs/arch.json` och `includes`-fragment som deterministiskt hoppar över tredjeparts-/genererade mappar i skanning, regler, dokumenthälsa, `cleanup`, `heat`, `diff`, `trend`, fingeravtryck och cache — hanterbart via `nordarch exclude add|remove`, `POST /api/exclude`, Översiktspanelen och 1-klicks **Undanta mapp** i Drift-inkorgen.

### Fas 7 — Leveransvakt, Riskradar & Windows-paketering (Stretchgoals)
*(Körs i 3:1-rytm från `1 / 3` -> Etapp 24 (`2 / 3`), Etapp 25 (`3 / 3`) följt av kort 3:1-städrunda, och därefter Etapp 26 för färdig Windows-paketering och uppdaterade `.exe`-binärer. 100 % lokalt, deterministiskt och utan nya tunga beroenden.)*

22. **Etapp 24 (Fas 7.1) — Leverans- & kontraktsvakt ("Granska AI:ns jobb på 10 sekunder")**
    - Samlad **Granska ändring**-vy i UI:t samt `nordarch review` mot `main`/vald bascommit: visar berörda byggklossar, nya/borttagna beroenden, brutna eller ändrade publika kontrakt (`api diff`), nya röda/gula arkitekturfynd och täckande testfiler.
    - 1-klicks **"Ge AI:n bakläxa"** (SV/EN) som samlar aktuella arkitektur- och kontraktsavvikelser från ändringen i ett färdigt korrigeringsuppdrag. *(3:1-räknare → `2 / 3`.)*
23. **Etapp 25 (Fas 7.2) — Riskradar ("Var gör nästa timme störst nytta?")**
    - Deterministisk prioritetsmotor (`nordarch hotspots` + **Riskradar**-vy i UI:t) som väger samman ändringshetta, sprängradie (`impact`), klossstorlek och saknad testtäckning till en rankad topp-5-lista (alltid mjuka prioriteringar, exit 0, 0 falska röda larm) — direkt användbar både för produktägaren och `NorthImprove`-loopen. *(3:1-räknare → `3 / 3`, följs av kort 3:1-städrunda.)*
24. **Etapp 26 (Fas 7.3) — Färdig `.exe` & Windows-paketering (`1.0.0`, KLAR)**
    - Byggt och installerat skarpa `1.0.0`-binärer med ikon **3A (Kolonnaden — sten & guld)** (`nordarch.exe` och `nordarch-app.exe` i `D:\.cargo\bin\` + Startmeny-genväg via `scripts/install.ps1 -CreateShortcut` + grönt `scripts/verify-release.ps1`).
    - Reproducerbar Windows-installation via `scripts/package.ps1` + Inno Setup 6 (`D:\Tools\Inno Setup 6`): `dist\NordArch-Setup-1.0.0-x64.exe` (svenska/engelska, egen ikon, Startmeny-genväg, automatisk `PATH` och avinstallation) samt `dist\NordArch-1.0.0-win-x64-portable.zip` + `dist\SHA256SUMS.txt`.

### Fas 8 — Dubblettvakt, Skrivspärrar & Leveranssignaler
*(Körs i 3:1-rytm från `0 / 3` -> kort städrunda efter Etapp 29. Noll tunga beroenden, noll ONNX Runtime eller molntjänster.)*

25. **Etapp 27 (Fas 8.1) — Automatisk dubblettdetektering (`nordarch dupes`, Lager 1)**
    - Deterministisk struktur- + namn-/signatur-/anropslikhet i Rust, Python, C# och TS/JS (`--file`, `--base`, `--zone`, `--threshold`, `--strict`, `--json`) med falsklarmskydd, `dupes allow|restore` i `rules.allow_duplicate_pairs` (inkl. `includes`-ägarskap) samt mjuk inkoppling i `review` och `setup`. *(Medveten avgränsning: utvärdera verkligt utfall först innan ev. valfritt lokalt Ollama-Lager 2 på `127.0.0.1` — aldrig ONNX.)* *(3:1-räknare → `1 / 3`.)*
26. **Etapp 28 (Fas 8.2) — Generellt skydd mot dubbelbygge (`canonical_blocks` + `nordarch guard`)**
    - Deklarativa officiella byggklossar (`canonical_blocks` i `docs/arch.json` och `includes`-fragment, kopplade till `find`/`brief`/`check`) med tre nivåer (`block`, `ratchet`, `warn`), språkmedveten tvätt (C#, Rust inkl. lifetimes & nästlade kommentarer, Python, TS/JS, SQL, AXAML) och `0` nya crates via befintlig `regex-automata`.
    - Blixtsnabb skrivvakt (`nordarch guard --hook-stdin` för Antigravity/Claude utan PowerShell-skal, `--file --stdin` och `--changed`) med radskiftstålig delta-koll, envägs-spärrhjul i `diff --strict` / `review`, ägarfils- och symbolkontroll i `check`, samt `nordarch setup --hooks` (`.agents/hooks.json` + `.githooks/pre-commit`). *(3:1-räknare → `2 / 3`.)*
27. **Etapp 29 (Fas 8.3) — Deklarativa skrivspärrar & omförsökstak (`arch.json` / `mission`)**
    - `frozen: true` på zoner/klossar samt `rules.readonly_paths` i `arch.json` (inkl. `includes`), kontrollerat mot Git-ändrade filer i `guard`, `diff --strict`, `review --strict`, `mission check` och `check`/hook.
    - Omförsökstak i `nordarch mission check` (`--max-failures N`): räknar konsekutiva misslyckanden i rad på **samma blockerande orsak** i `.nordarch/mission.json`, nollställs vid grönt (`0` skrivningar vid `--root`), och ger en tydlig **ESKALERA / STOPPA LOOP**-signal. *(3:1-räknare → `3 / 3`, följs av kort städrunda.)*
28. **Etapp 30 (Fas 8.4) — "Grunda gränssnitt" & maskerad hemlighetskoll**
    - Mjuk "grunda gränssnitt"-signal i `hotspots`/`review` (exkl. `hub`/datamodeller) samt diff-baserad, maskerad hemlighetskoll på tillagda `+`-rader i `nordarch review --base main` (och `guard`).
