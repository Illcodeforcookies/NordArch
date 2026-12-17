# NordArch — Masterplan

> **Status:** Fas 1 Etapp 1–5 (automatiskt Go/No-Go-prov klarat) · Väntar på produktägarens 10-sekundersblick för GO till Fas 2  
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
  - Strikta skrivskyddade syskonprojekt: hela `D:\Projects\NordCivil*`-familjen (får aldrig röras), `D:\Projects\NorthImprove`, `D:\Projects\NordPillar`, `D:\Projects\_ProjektMall`, `D:\Projects\_Ideer`.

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

### Fas 2 — Skjuts medvetet upp till efter **GO**
- Skrivande atomiska snabbknappar & CLI (`block add`, `matrix set`, `drift approve/reject`, `proposal add`), `flow`- och `matrix`-CLI, övriga 3 One-Page-linser (*Flödespartitur*, *Kantfallsmatris*, *Byggkloss-katalog*), `includes`-filsplit för 80–500+ noder, Git-worktree spöklager, extra färgteman, fler språkskannrar (t.ex. C#/TypeScript/Go för `NordCivil`) samt koppling till `NorthImprove`.
