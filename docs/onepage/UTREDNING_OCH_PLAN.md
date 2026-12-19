# NordArch — Förstudie, Beslut & One-Page-ritning för Fas 1 (2026-12-17)

> **Status:** Förstudie & Steg 1–4 i `utforska-forst` **KLARA** (alla 6 vägval beslutade, teknikval låst, 4 One-Page-blad ritade). **0 rader kod skrivna ännu.**  
> **One-Page-bladen för Fas 1:**
> - `ONEPAGE_01_KONTRAKT_OCH_ARKITEKTUR.md` — Ägarskaps-split, minimalt `docs/arch.json`, acyklisk Rust+HTML5-arkitektur & licenser
> - `ONEPAGE_02_UI_STADSPLAN_OCH_LINSER.md` — Skärmritning av Fast Stadsplan, 3 zoomnivåer, 4 snabbknappar & 4 linser
> - `ONEPAGE_03_AGENT_CLI_OCH_REGLER.md` — Trafikljusmatris (Grön/Gul/Röd), Agent-CLI med tokenbudgetar & tidsbudget
> - `ONEPAGE_04_FAS1_GO_NOGO.md` — Fas 1-avgränsning, 3 token-frågor, injicerade fällor & Go/No-Go-matris
>
> **Så startar du Fas 1-bygget när du vill (klistra in i ny chatt):**
> *"Läs `D:\Projects\NordArch\docs\onepage\UTREDNING_OCH_PLAN.md` och de 4 `ONEPAGE_*.md`-bladen i samma mapp. Starta Fas 1 i repot `D:\Projects\NordArch` med test först, etappvis dubbel granskning och det hårda Go/No-Go-provet mot `NorthImprove` och `NordPillar`."*

---

## 1. Grundidé & Kärnkrav (First Principles)

**NordArch** *(tidigare arbetsnamn NorthMap)* är ett lokalt, blixtsnabbt **One-Page-arkitekturverktyg** inspirerat av **Obsidians** öppna lokala filer och **Stone Librandes** *One-Page Design Philosophy* (GDC 2010), designat som ett fristående verktyg i **NorthImprove-sviten**.

### Produktägarens 4 bärande krav
1. **Hjälpa till att bygga & hålla ren programvaruarkitektur** — från första ritning före kod till levande övervakning under bygge.
2. **Blixtsnabbt** — omedelbar start och mjuk 60–120 FPS zoom/sökning även i stora projekt (100–500 moduler).
3. **Extremt snålt på AI-tokens** — **två gränssnitt mot en enda sanning**: ett visuellt **Människo-UI** för överblick + ett kirurgiskt **Agent-UI** som levererar exakt delkarta på ~60–250 tokens i stället för att AI:n läser 40 filer.
4. **Lösa "hårbollsproblemet" i stora nodkartor** — semantisk zoom + blixtsnabb sök-strålkastare (`Ctrl+K`), aldrig 300 rutor i ansiktet samtidigt.

### En sanning på disk → fyra konsumenter (0 dubbelkod)
```text
             ┌──────────────────────────────┐
             │  docs/arch.json              │  ← Enda sanningen (ren logik, 0 pixlar)
             │  docs/arch.layout.json       │  ← Bara mänskliga positioner & tema (AI läser ej!)
             └──────────────┬───────────────┘
      ┌─────────────────────┼─────────────────────┬─────────────────────┐
      ▼                     ▼                     ▼                     ▼
 Människo-UI          Agent-UI (CLI)       Arkitekturtester      NorthImprove-sviten
 (3-nivå-zoom,        (0 fasta tokens,     (Läser samma fil →    (Läser ~120 tokens i
  Ctrl+K-strålkastare, ~60-250 tokens per   ersätter dubbelkod    `context` + statusrad
  4 One-Page-linser)   kirurgisk fråga)     i test_architecture)  i `dashboard`)
```

**Svit-principen:** `NordArch` (eget repo `D:\Projects\NordArch`) och `NorthImprove` importerar **aldrig** varandra i kod — det enda som kopplar ihop dem är det öppna filkontraktet `docs/arch.json`. Då fungerar NordArch från minut 1 i *alla* nya projekt (inkl. via `D:\Projects\_ProjektMall`) samtidigt som NorthImprove kan använda det rakt av.

---

## 2. Varför 9 av 10 arkitekturverktyg dör efter 2 veckor & vår hårda Nej-lista

### De 5 dödsfällorna vi måste konstruera bort från början
1. **Synk-skavet (dubbel bokföring):** Om en karta måste uppdateras för hand bredvid koden blir den inaktuell samma vecka och tappar allt förtroende. *(Redan i NorthImprove med 23 filer underhålls beroendelistan idag manuellt på två ställen: `docs/ARKITEKTUR.md` och `tests/test_architecture.py`.)*
2. **Hårbollsgrafen:** Redan i lilla `NorthImprove` (23 filer, 0 undermappar, 56 pilar) pekar **17 av 22 övriga moduler in i `model.py`** — samtidigt som 41 % av alla pilar är transitivt redundanta. På `NordPillar` (~145 Rust-filer) eller ett 500-filsprojekt blir en platt nodgraf helt oläslig. Människans öga klarar max **7–15 grupper per vy**.
3. **Manuell pill-layout som pajar:** Måste du flytta rutor för hand som i Miro varje gång 5 nya filer tillkommer, ger alla upp efter två veckor.
4. **Falsk säkerhet från ytliga importskannrar:** En enkel regex-skanner missar omexporter (`model.py` återexporterar `validation`, Rust `pub use`) eller skapar falska cirklar från testkod (`#[cfg(test)]`).
5. **Verktyget saknar "tänder" i vardagen:** En väggaffisch dör. Bara en karta som **både testerna, hooksen och AI-agenterna faktiskt använder varje dag** hålls levande automatiskt.

### Hård Nej-lista (vad NordArch ALDRIG får försöka vara)
- **ALDRIG en ritapp / whiteboard (Miro/Excalidraw-klon):** Inga frihandsstreck, klisterlappar eller manuell pil-dragning punkt för punkt.
- **ALDRIG en kodredigerare eller IDE.**
- **ALDRIG en platt "visa alla 500 filer samtidigt"-graf.**
- **ALDRIG molntjänst, databas eller binär inlåsning.**
- **ALDRIG en tung Electron-/Chromium-klump** eller spelmotor.
- **ALDRIG långa prose-dokument eller fladdrande körloggar inne i `docs/arch.json`** (peka bara med korta ID:n som `"D14"` mot `docs/DECISIONS.md` och läs mätdata från en separat fil).
- **ALDRIG AI-gissningar i kärnan:** Skanning, regelkontroll och layout är 100 % deterministiska.

---

## 3. Datamodellen: Ägarskaps-split (4 filer, 1 skrivägare var)

### Hård separation av avsikt, layout, kodcache och AI-förslag
- **`docs/arch.json` (Enda sanningen — bara Avsikt & Regler):** Deterministiskt sorterad UTF-8 JSON. Versioneras i Git. Innehåller **aldrig** föränderlig kodfakta (radantal, fillistor, råa importer) → 0 merge-krockar vid vanliga kodändringar.
- **`docs/arch.layout.json` (Bara UI:t):** Kvarterspositioner (5–10 kvarter), kollapsade grupper och tema. **AI:n öppnar aldrig denna fil (0 tokens).** Kan raderas utan dataförlust.
- **`.nordarch/observed.json` (Bara kodskannern, git-ignorerad cache):** Uppmätta filer, radantal, AST-importer och symboler; byggs om på < 50 ms.
- **`.nordarch/proposals/*.json` (Bara parallella AI-agenter, git-ignorerad):** Förslag på nya byggklossar/kantfall från worktrees → visas i morgonens Gula Drift-inkorg utan att skriva över ritningen.

### De 5 minsta byggstenarna i `docs/arch.json` *(0 dubbeldata: `blocks` = kartnoder + Byggkloss-karta)*
1. **`meta` & `rules`:** Språk, rotmappar, `max_file_lines` (`600`), `allow_cycles: false`, `unmapped_file_mode: "warn_quarantine"` samt **`forbid_tag_deps`** för horisontellt sidovärldsskydd (t.ex. `pure` får aldrig dra in `io`/`git`/`shell`/`ui`).
2. **`zones` (Nivå 1 — Kvarter):** 4–10 stora domäner/kvarter med `id`, `name`, `layer`, `allowed_deps` och valfri `display: "bus"` för delade Grundplatta-nav.
3. **`blocks` (Nivå 2 — Byggkloss-först):** Förenar kartnod och Byggkloss-karta i en enda post: `id`, `zone`, `summary`, `status` (`planned | active | deprecated`), `tags`, `paths` (filer/globbar som klossen äger), valfri `facade` (publik ingångsfil som skyddar privata underfiler) och `symbols` (officiella namn mot dubbelkod). Under skalet analyseras alltid **exakt filnivå**.
4. **`flows` (Flödespartitur med tidsbudget):** Nyckelflöden med `trigger`, total `budget_ms` och ordnade `steps` (`block`, `action`, `budget_ms`).
5. **`matrices` (Top-Down Kantfallsmatris):** 2D-tabell (`rows` × `cols`) där varje cell har `{ expect, owner, test }`. Tom cell = röd lucka; cell utan `test` = gul varning.

**Skalning 1 → 500+ moduler:**
- **1–80 noder:** En enda kompakt `docs/arch.json` (~10–35 KB; hela NorthImprove ryms på ~300 rader / ~12 KB).
- **80–500+ noder:** Valfritt `"includes": ["arch/core.arch.json", ...]` så `docs/arch.json` blir ett lätt domänindex och varje domän äger sin egen fil (noll merge-krockar mellan parallella agenter), medan motorn slår ihop allt sömlöst i minnet.

---

## 4. Två gränssnitt: Människo-UI & Agent-UI

### A. Människo-UI (10-sekundersblick utan hårboll)
- **3-nivåers semantisk zoom (innehållet byts, inte bara skalan):**
  1. **Nivå 1 — Systemvy (Standard i stora projekt):** Visar *bara* de 4–10 kvarteren/zonerna skiktade per lager med klumpade pilar (`Sandlåda → Grundplatta · 14`) och hälsostatus. Även 500 filer ser ut som ~8 lugna kvarter.
  2. **Nivå 2 — Fast Stadsplan:** Låsta kvarter med kompakt **2D-rutnät** inuti + **Grundplatta** i botten för delade nav (port-märken i stället för linjegardin) och transitiv reduktion på som standard. Visar radantal (`558/600`) och ev. röda/gula signaler.
  3. **Nivå 3 — Klosskort & Filer:** Sidopanel med filer, fasad, officiella symboler, kantfall, **1-hopps ego-läge** samt de 4 snabbknapparna.
- **Sök-strålkastare (`Ctrl+K`):** Omedelbar sökning över domäner, moduler, byggklossar, symboler, filer och kantfall → belyser träffen + 1-hoppsgrannar och dimmar allt annat.
- **4 fokuserade One-Page-linser (en i taget, aldrig rörig soppa):**
  1. *Karta* (inkl. 1-klicks **"Visa bara problem"**)
  2. *Flödespartitur* (tidsstaplar mot röd budgetlinje)
  3. *Kantfallsmatris* (trafikljus: grön/gul/röd lucka)
  4. *Byggkloss-karta* (sökbar katalog mot dubbelkod)

### B. Agent-UI (90 %+ tokenbesparing i praktiken)
- **Viktig upptäckt — Rent CLI slår MCP-server på tokens:**
  - En lokal MCP-server med 8 verktyg injicerar **700–1 500 fasta tokens i varje systemprompt i varje samtal** — även när man inte jobbar med arkitektur — och kan inte köras i Git-hooks eller `verify.ps1`.
  - **Rent CLI (`nordarch ...`)** kostar **0 fasta tokens**, fungerar med alla AI-agenter (Antigravity, lokala modeller, nattmotor) och direkt i hooks/tester. *(En valfri `nordarch mcp`-adapter kan alltid läggas på senare utan att tvinga på tokentullen.)*
- **Kompakt radtext som standard + hårt `--max-tokens` (t.ex. `220`):** Aldrig svällande pretty-JSON som standard; om svaret kapas visas en enda rad `... (+11 more; narrow with --domain or --depth 1)`.
- **8 kirurgiska kommandon:**
  - `overview` (~100–180 t) — domäner, lager, drift-sammanfattning.
  - `find <ord>` (~60–140 t) — söker byggklossar/symboler/moduler (*huvudvapen mot dubbelkod!*).
  - `focus <nod|fil> [--depth 1]` (~120–240 t) — kort om nod, filer, tillåtna deps, anropare, byggklossar, kantfall.
  - `impact <nod|fil> [--depth 2]` (~80–200 t) — sprängradie nedströms + berörda flödesbudgetar.
  - `path <A> <B>` (~50–110 t) — rakt ja/nej på *"Får A importera B utan lagerbrott eller cirkel?"*.
  - `flow <id>` (~90–180 t) — steg-för-steg-partitur med tidsbudget.
  - `matrix [id|nod] [--gaps]` (~90–220 t) — relevanta kantfall eller enbart luckor.
  - `check [--strict]` (~15 t när allt är grönt!) — jämför `arch.json` mot verklig kod på disk (cirklar, otillåtna importer, o-mappade filer, `> 600` rader, saknade symboler).

---

## 5. Ärlig teknikjämförelse & uppmätta fakta på denna dator *(LÅST → Spår 1: Rust-kärna + byggfri HTML5-vy)*

### Uppmätta fakta här på maskinen (`D:\`)
- **Kallstart Agent-CLI (`< 50 ms`-krav):** Uppmätt lokalt på Windows: enbart `python -c "import json"` tar **~60 ms** (ett helt Python-CLI hamnar på **75–130 ms** utan bakgrundsprocess). En kompilerad **Rust-binär** svarar på **~3–15 ms**.
- **Lokalt installerade verktyg idag:** `python 3.12`, `cargo` (`D:\.cargo`), `dotnet`, `msedge.exe` finns; **`node` finns inte på PATH idag**.
- **Viktig licensfälla undviken i förväg:** Populära graf-layouterna **`ELK / elkjs` (EPL-2.0/GPL-3.0)** och **`Graphviz` (EPL-1.0)** är **OTILLÅTNA** mot våra licensregler (`MIT/BSD/Apache-2.0/Boost/ISC`). Använd egen liten deterministisk skiktlayout i kärnan (eller MIT-bibliotek som `rust-sugiyama` / `@dagrejs/dagre`).

### Tre teknikspår sida vid sida (för 500 noder på Windows)

| Kriterium | Spår 1: Rust-kärna + lokal webbvy *(HTML5 Canvas/WebGL + lätta HTML-paneler; ev. Tauri/WebView2 senare)* | Spår 2: Ren nativ Rust-app *(`egui`/`wgpu` eller `iced`)* | Spår 3: C# + Avalonia UI *(Electron & Godot avfärdade)* |
| :--- | :--- | :--- | :--- |
| **Starttid & 500-nodsflyt** | ~200–450 ms start, **60–120 FPS** på Canvas/WebGL (~120–200 MB RAM) | **30–100 ms** start, **120+ FPS**, 15–40 MB RAM | ~250–500 ms start; **60–120 FPS** med egen Skia-ritkontroll |
| **Text, Hi-DPI, `Ctrl+K` & Matris-tabeller** | **Bäst** — Windows DirectWrite, perfekt Hi-DPI, knivskarpa tabeller & copy-paste gratis | **Svagast** (`egui` mjukare text på 125–150 % DPI; bökiga tabeller) / Medel (`iced`) | **Mycket bra** — Skia Hi-DPI & mogna datatabeller (håll sig till MIT-kärnan) |
| **Agent-CLI (`< 50 ms`)** | **~3–15 ms** (**PASS**) *(OBS: med Python-kärna ~75–130 ms)* | **~3–15 ms** ur samma `.exe` (**PASS**) | ~50–120 ms (kräver NativeAOT ~15–30 ms) |
| **Utvecklingsfart & AI-iteration** | **Snabbast på snyggt UI** (HTML/CSS utan omkompilering; 0 Node-krav med ren ES-JS + Canvas) | **Långsammast** för rikt tabell-/panel-UI | Medel, men introducerar ett 3:e språk (.NET) bredvid Python & Rust |
| **Automatiska "Ögon" (skärmdumpar)** | Stark (`cargo test` + `msedge --headless`) | Mer pyssel (`egui_kittest` kräver inbäddade typsnitt) | Mycket stark (`Avalonia.Headless` + Skia) |
| **Licens & enkelhet** | 100 % MIT/Apache-2.0, men 2 språk (Rust + JS) | 100 % MIT/Apache-2.0, **1 språk & 1 `.exe`** | MIT/BSD-3 i kärnan; extra ekosystem |

*(Beslut 2026-12-17: Spår 1 — Rust-kärna direkt + byggfri HTML5 Canvas/CSS/DOM-vy i `msedge.exe --app` — låst för att klara `< 50 ms` CLI och exakt Python+Rust-skanning redan i Fas 1.)*

---

## 6. Beslutade vägval *(LÅSTA 2026-12-17 efter dubbel oberoende granskning)*

1. **Sanning vid konflikt & låsnivå — BESLUT: Låsta Zoner + Sidovärldsskydd + Gult Morgonfack (1B)**
   - `docs/arch.json` lagrar bara avsikt och regler (aldrig radantal, fillistor eller råa importer).
   - Privat hjälpfil inom en godkänd kloss (t.ex. 600-raderssplitt kl. 03) ger **Grönt**; cirkel, förbjuden zonkontakt, sidovärldsbrott (`pure → io/git/shell`), fasadbrott eller `> 600` rader ger **Rött stopp**; helt ny okänd fil ger **Gult Morgonfack** (rött vid `--strict` före merge).
2. **Layout & mänskligt rumsligt minne — BESLUT: Fast Stadsplan (2B)**
   - 4–10 låsta kvarter i skiktad ordning, kompakt **2D-rutnät** inuti varje kvarter, **Grundplatta** i botten för delade nav (`model`, `storage`, `trace` med diskreta port-märken; pilar tänds vid klick/hovring) samt **transitiv reduktion** på som standard.
3. **Nod-granularitet (Dag 0 → 500 filer) — BESLUT: Byggkloss-först (3B)**
   - Zon → Byggkloss → Filer (i zoom 3/sidopanel) med **exakt fil-/modulnivå under skalet** för cirklar, regler och kirurgisk `impact`. Fungerar på Dag 0 (0 filer), på platta `NorthImprove` (23 filer, 0 undermappar) och på 500-filsprojekt.
4. **Redigering i v1 — BESLUT: Röntgen + 4 snabbknappar i sidopanel (4B)**
   - Ingen frihandspil-ritning på kartan. V1-interaktion: (1) Ny planerad kloss, (2) Lägg till kantfall, (3) Godkänn/Avslå gul drift, (4) Markera klossar → Kopiera AI-uppdrag. *(I Fas 1 Go/No-Go-provet byggs först röntgen + kvartersdragning + Kopiera AI-uppdrag; de 3 skrivande snabbknapparna följer i Fas 2 efter GO.)*
5. **Teknikvalet — BESLUT: Spår 1 — Rust-kärna direkt + byggfri HTML5 Canvas/CSS/DOM-vy**
   - En enda fristående `nordarch.exe` (`~5–15 ms` CLI), 100 % ren Rust utan C-kompilatorkrav med verifierade MIT/Apache-2.0-crates (`serde`, `serde_json`, `syn`, `rustpython-parser`, `tiny_http`, `walkdir`, `globset`), öppnar UI som rent eget Windows-fönster via `msedge.exe --app=http://127.0.0.1:<port>` (0 Node.js, 0 Electron).
6. **Samtidigt arbete (Människa + parallella AI-agenter) — BESLUT: Ägarskaps-split + atomiska patch-klick (5B+5C)**
   - Skilda skrivägare per fil eliminerar både UI-krockar och parallella Git-worktree-konflikter; alla skrivande sidopanelsklick kör exakt samma atomiska patch-motor (`tmp` + rename + fillås) som CLI:t.

---

## 7. Det obarmhärtiga Fas 1 Go/No-Go-provet *(detaljer i `ONEPAGE_04_FAS1_GO_NOGO.md`)*

Innan någon tid läggs på polering eller Fas 2-linser testas den minimala Fas 1-prototypen (`nordarch.exe` med `scanner_py` + `scanner_rs` + 6 läs-CLI-kommandon + Fast Stadsplan-UI med `Ctrl+K` och *"Kopiera AI-uppdrag"*) skarpt mot **två riktiga kodbaser på `D:\`**:
1. **`NorthImprove`** (23 `.py`-filer, 7 429 rader, 0 undermappar, `model.py`-nav med 17 inkommande pilar).
2. **`NordPillar`** (~145 `.rs`-filer i 5 crates — verkligt flercrate-projekt med `pub use` och `#[cfg(test)]`).

### Hårda krav för GO (alla måste klaras)
- **Mänsklig 10-sekundersblick:** På både `NorthImprove` och `NordPillar` ska en människa på **≤ 10 s** (utan kodredigerare) peka ut lager/crates, flödesriktning, de 2 mest centrala nav-noderna samt sprängradien för `model.py` / kärnmodul utan hårboll.
- **Uppmätt AI-tokenbesparing (3 verkliga frågor, Före vs. Efter):**
  - **≥ 75 % färre indata-tokens** på `NorthImprove` och **≥ 85 % färre indata-tokens** på `NordPillar` vid bibehållen 100 % korrekthet.
- **100 % facit-träff (0 falska grönflaggor):**
  - Fångar 100 % av `tests/test_architecture.py` + 3 injicerade fel (otillåten import, cirkel, re-export-kedja) i `NorthImprove`, och ger **0 falska cirklar** från `#[cfg(test)]` i `NordPillar`.
- **Fart & skala:** Agent-CLI **< 50 ms** (med Rust-kärna), synlig `NordPillar`-karta **≤ 500 ms**, samt **≥ 60 FPS** och 0 överlappande rutor på en syntetisk **500-nodersfil**.

### No-Go-bromsar (omtag direkt!)
- Tokenbesparingen blir **< 60 %**, eller `NordPillar`-kartan kräver manuell handstädning för att bli läsbar på 10 s, eller Rust-skannern ger så mycket falskt brus att man ändå måste dubbelkolla koden för hand.
