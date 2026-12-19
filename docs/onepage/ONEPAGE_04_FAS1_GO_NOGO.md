# ONE-PAGE 04: Fas 1 — Avgränsning & Obarmhärtigt Go/No-Go-prov
**Projekt:** NordArch (Fas 1) | **Datum:** 2026-12-17 | **Princip:** Bevisa eller fäll idén före all polering (`utforska-forst` Steg 5)

---

## 1. Knivskarp avgränsning för Fas 1 *(Bygg bara kärnan som kan bevisa/fälla värdet!)*

| Byggs i Fas 1 *(minsta skarpa prototyp)* | Skjuts medvetet till Fas 2 *(rör EJ före GO!)* |
| :--- | :--- |
| **Rust-kärna (`nordarch.exe`):** `schema`, `storage`, `scanner_py` (`rustpython-parser`), `scanner_rs` (`syn`, inkl. `pub use` & `#[cfg(test)]`), `analyzer`, `agent_format`, `local_server` (`tiny_http`) | Ytterligare språkskannrar (TypeScript, C#, Go) |
| **6 CLI-kommandon:** `check [--strict]`, `overview`, `find`, `focus`, `impact`, `path` | Skrivande CLI-patchar (`block add`, `matrix set`, `drift approve`, `proposal add`) samt `flow` / `matrix` CLI |
| **Minsta Stadsplan-UI (`nordarch ui` i Edge `--app`):** Nivå 1 (Systemvy), Nivå 2 (Fast Stadsplan med låsta kvarter, 2D-rutnät & Grundplatta), Nivå 3 (Klosskort i sidopanel), `Ctrl+K`, *"Bara problem"*, *"Dölj omvägar"*, kvartersdragning (`arch.layout.json`) samt **1-klicks "Kopiera AI-uppdrag"** | De andra 3 snabbknapparna i sidopanelen (Ny planerad kloss, Kantfall, Godkänn drift), de 3 extra grafiska linserna (*Flödespartitur*, *Kantfallsmatris*, *Byggkloss-katalog*), `includes`-filsplit, Git-worktree spöklager, färgteman |
| **2 riktiga facit-projekt + 1 syntetisk stresstest:** `NorthImprove` (23 `.py`-filer), `NordPillar` (~145 `.rs`-filer i 5 crates) samt 500-noders syntetisk testfil | Paketering/installatör, onboarding-guide, NorthImprove-svitintegration |

---

## 2. De 3 verkliga token-duellfrågorna *(Före utan NordArch vs. Efter med NordArch)*

Samma 3 frågor ställs mot både **`NorthImprove`** och **`NordPillar`**. Vi räknar verkliga indata-tokens (filer lästa i fulltext vs. svar från `nordarch`) och kontrollerar **100 % identisk faktakorrekthet**:

| # | Verklig arkitekturfråga (vardagsfall för en AI-agent) | Utan NordArch *(Före)* | Med NordArch *(Efter)* |
| :---: | :--- | :--- | :--- |
| **Q1** | *"Finns det redan en byggkloss för hemlighetskontroll / mätutvinning (resp. motsvarande kärnförmåga i NordPillar), och var bor den?"* | Söka & öppna 5–15 filer | `nordarch find <ord>` (~60–140 t) |
| **Q2** | *"Om vi ändrar gränssnittet i `gates` (resp. kärnmodul i NordPillar), vilka moduler/filer träffas nedströms?"* | Läsa 10–30 filer för att spåra importer | `nordarch impact <kloss>` (~80–200 t) |
| **Q3** | *"Får modul A importera modul B utan lagerbrott, sidovärldsbrott eller cirkel?"* | Läsa `ARKITEKTUR.md` + test + källfiler | `nordarch path <A> <B>` (~50–100 t) |

---

## 3. De 3 injicerade fällorna + `NordPillar`-testet *(100 % facit-träff, 0 gissningar)*

Körs i isolerade tempkopior (rör aldrig riktiga projektfiler):
1. **Fälla 1 — Sidovärldsbrott (`NorthImprove`):** Lägg till `import northimprove.storage` i `gates.py` → `nordarch check` **MÅSTE** returnera 🔴 **RÖD** (`pure → io`, exit 1).
2. **Fälla 2 — Cirkelberoende (`NorthImprove`):** Lägg till `import northimprove.runner` i `gates.py` (när `runner.py` redan importerar `gates`) eller `import northimprove.model` i `validation.py` → `nordarch check` **MÅSTE** returnera 🔴 **RÖD** med exakt cirkelkedja (exit 1).
3. **Fälla 3 — Fasadbrott & re-export-kedja (`NorthImprove`):** (a) Importera privat underfil (utbruten `runner_eval.py`) från `briefing.py` förbi fasaden `runner.py` → 🔴 **RÖD** fasadbrott (medan samma fil importerad av `runner.py` ger 🟢 **GRÖN**); samt (b) följ återexporter via `model.py`/`git_ops.py` så inga förbjudna beroenden kan smygas in bakvägen.
4. **Fälla 4 — Rust-verklighet (`NordPillar`, ~145 `.rs`-filer):** Skanning ger **0 falska cirklar** från `#[cfg(test)]`-moduler och spårar `pub use`-omexporter mellan crates utan krasch.

---

## 4. Hård Go/No-Go-matris *(Alla 6 kriterier krävs för GO — annars omtag direkt!)*

| # | Kriterium | Hårt GO-krav | NO-GO-broms *(avbryt & tänk om!)* | Uppmätt utfall *(fylls i efter prov)* |
| :---: | :--- | :--- | :--- | :--- |
| **1** | **Mänsklig 10-sekundersblick** | Daniel pekar på **≤ 10 s** (utan kodredigerare) ut zoner, flödesriktning, 2 största nav och sprängradie på både `NorthImprove` & `NordPillar` | Kartan kräver manuell handstädning eller ser ut som en hårboll | **PASS (GO 2026-12-17):** Produktägaren granskade live i `nordarch ui`, såg direkt verkliga cirkelberoenden och arkitekturvärde samt gav uttryckligt **GO** för Fas 2. |
| **2** | **Uppmätt tokenbesparing** | **≥ 75 % färre tokens** på `NorthImprove` och **≥ 85 % färre** på `NordPillar` vid 100 % rätt svar (Q1–Q3) | Besparingen blir **< 60 %** eller tvingar AI:n att ändå läsa filerna | **PASS:** `NorthImprove` **99,9 %** (`79 663 → 116 t`); `NordPillar` **99,7 %** (`54 955 → 155 t`), 100 % rätt |
| **3** | **100 % facit-träff (`NorthImprove`)** | Fångar 100 % av `test_architecture.py` + Fälla 1, 2 & 3 (0 falska grönflaggor) | Missar något av felen eller ger fel exitkod | **PASS:** `0 red` baslinje (`23` filer, `14` klossar), fångade Fälla 1–3b + paritet (`6/6` med exit 1) |
| **4** | **Skarp Rust-skanning (`NordPillar`)** | **0 falska cirklar** från `#[cfg(test)]` och läsbar crate-karta ur lådan | Så mycket falskt brus att man måste kontrollera koden för hand | **PASS:** `142` `.rs`-filer i `15` klossar, `0` parse-fel, `0` zonbrott, `0` falska `#[cfg(test)]`/cross-crate/`lib.rs`-cirklar |
| **5** | **Fart (CLI & UI)** | Agent-CLI **< 50 ms** på båda projekten; synlig `NordPillar`-karta **≤ 500 ms** | CLI > 100 ms eller seg start | **PASS:** CLI `19,14–20,46 ms` (`NI`), `38,16–41,12 ms` (`NP`); UI median `260,7 ms` (`NI`) & `370,4 ms` (`NP`) |
| **6** | **500-noders skala & ren layout** | **≥ 60 FPS** zoom/pan/`Ctrl+K` och **0 överlappande rutor** på syntetisk 500-nodersfil | Lagg (< 30 FPS) eller överlappande rutor/text | **PASS:** Laddning `176,5 ms`, snitt-ramtid `3,87 ms` (`~258 FPS`), `Ctrl+K` `0,60 ms`, `0` överlapp |

**Slututfall (2026-12-17):** **GO (6/6 kriterier uppfyllda)** — Fas 1 godkänd för övergång till Fas 2.

---

## 5. Arbetsplats när du ger grönt ljus för bygge
- **Repo:** `D:\Projects\NordArch` *(importerar aldrig kod från `NorthImprove` — enda kopplingen är öppna filkontraktet `docs/arch.json`)*.
- **Första etapp vid byggstart:** Initiera Cargo-projekt (`D:\.cargo`), verifiera licenser i `THIRD_PARTY_NOTICES.md`, lägg röda tester först, bygg `schema` + skrivskyddad `storage` och koppla in `cargo test` i `kvalitet-och-stop.ps1` och `verify-release.ps1`.
