# Överlämningslogg — NordArch

*Håll den här filen kort (10-sekundersblick) så varje ny session kommer rätt direkt.*

## Senaste status (2026-12-19)
- **Nuläge (`1 / 3` — Etapp 23 klar, redo för nästa etapp):**
  - **Ändringshetta & dolda Git-kopplingar (Etapp 23, `src/analyzer_heat.rs`, `src/storage_heat.rs`, `src/agent_format_heat.rs`, `ui/heat.js`, `ui/canvas_heat.js`):** Beräknar ändringshetta per kloss (`commits`, `churn_lines`, `heat_pct`, `heat_level`, `hot_files`) och dolda samändringar utan direkt kodpil (`shared_commits`, `confidence_pct`, `jaccard_pct`, masscommit-filter). Exponeras via `nordarch heat [--days 30|90] [--min-commits N] [--zone Z]`, skrivskyddad `GET /api/heat` samt valbar **Hetta**-värmelins på Stadsplanen (30d/90d-väljare, dubbelriktade bågar, färgblind-säker palett, 1-klicks **Kopiera AI-uppdrag: Undersök dold koppling**).
  - **3:1-städrunda (0 nya funktioner):** Delade `src/analyzer_patch.rs` acykliskt (`550 → 289` rader + `src/analyzer_patch_rules.rs` `319` rader) och bröt ut `ui/app_events.js` (`266` rader) ur `ui/app.js` (`591 → 360` rader) med gemensam `closeOverlayPanels`-hjälpare.
  - **Klickbara pilar (Etapp 22, `src/analyzer_edge_why.rs`, `ui/edge_inspector.js`):** Klick på valfri pil `A → B` på Stadsplanen visar exakta filkopplingar, omexportkedjor, symboler (`fil:rad`), regelbrott/cirkelstatus samt 1-klicks **"Kopiera AI-uppdrag: Kapa denna koppling"** (SV/EN). Även via `nordarch why <A> <B>` och skrivskyddad `GET /api/edge?from=<A>&to=<B>`.
  - **Samlad städkoll (Etapp 21, `src/analyzer_cleanup.rs`, `ui/cleanup.js`):** Samlar troligen oanvända filer, troligen oanvända publika symboler och utgående (`deprecated`) klossar (`ready_to_delete`), synkat med `rules.allow_unused` i `nordarch cleanup`, `nordarch api`, Kontraktsfliken och **Städkoll**-panelen.
  - **SQL- & databasstöd (Etapp 20, `scanner_sql`, `scanner_cs_sql`):** Skannar `.sql`-filer (SQLite 3 & PostgreSQL), kopplar tabellreferenser från C# till `.sql`-scheman och fångar `unsafe_sql` samt `sql_boundary`.
  - **Installation (`D:\.cargo\bin\`):** Både `nordarch.exe` och `nordarch-app.exe` uppdaterade (`0` byte på `C:\`).
  - **1-klicks förhandsvisning & utforskare:** `Byt projekt`-utforskaren visar enheter/mappar och märker ut både uppsatta projekt (`arch.json`) och övriga kodprojekt (`Förhandsvisning` — 0 filer skapas/ändras).
- **Generalprovskvitton (100 % skrivskyddade, `0` ändrade filer i alla målrepon):**
  - **18A (`NorthImprove`, `24` källfiler):** `init` placerar `cli`/`dashboard`/`briefing` i `Gränssnitt` (`0` röda), UI `112,6 ms`.
  - **18B (`NordPillar`, `143` källfiler):** `world_core` kopplar `18` workspace-tester, skarp UI `293,6 ms`, `0` krascher/överlapp.
  - **18C (`NordCivil`, `6 784` totalfiler / `1 752` källfiler, `25` `.csproj`, `MangdaStudio.sln`):** `0` ändrade filer, `30` klossar, `0` överlapp/JS-fel, Dag 1-trend över `6` commits.
- **Verifiering (Etapp 23):** `scripts/verify-release.ps1` (**GODKÄND 6/6**, `0` Clippy-varningar, alla tester inkl. `5/5` i `tests/heat_tests.rs`, `6/6` i `tests/cleanup_tests.rs` och `4/4` i `tests/edge_why_tests.rs` gröna, **`nordarch check --strict`: `OK 118 files · 12 blocks · 0 red · 0 yellow`**, `162/162` filer `<= 600` rader, `0` hemligheter/mojibake i `192` filer, CLI median `13,7 ms`). `nordarch cleanup --lang sv`: `0/0/0`. `python scripts/test_ui_e2e_heat.py` (5 skärmdumpar inkl. icke-Git EN, `0` JS-fel, `0` ändrade filer) och `python scripts/test_ui_e2e.py` (Scenario A/B/B2/C, `500` noder `5,14 ms`/ruta, `0` överlapp): gröna.

## Daglig användning (för produktägaren)
1. **Utan terminal:** Dubbelklicka på `nordarch-app.exe` (eller kör `scripts/install.ps1 -CreateShortcut` en gång för Startmeny-genväg).
2. **Med terminal / AI-agenter:** Kör `nordarch ui` i valfri kodmapp (öppnar som `Förhandsvisning` om `docs/arch.json` saknas), eller `nordarch setup --write` för att spara karta + AI-hook.
