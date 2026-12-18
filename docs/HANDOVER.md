# Överlämningslogg — NordArch

*Håll den här filen kort (10-sekundersblick) så varje ny session kommer rätt direkt.*

## Senaste status (2026-12-18)
- **Nuläge (`1 / 3` — Etapp 20 klar: SQLite 3 + PostgreSQL + C# databas-/injektionsvakt, 1-klicks aktivering, teckenförklaring & cirkelundantag):**
  - **SQL- & databasstöd (`scanner_sql`, `scanner_cs_sql`):** Skannar `.sql`-filer (SQLite 3 & PostgreSQL), kopplar tabellreferenser från C# (`Microsoft.Data.Sqlite`, `Npgsql` m.fl.) till `.sql`-scheman och fångar osäker SQL (`unsafe_sql`: interpolering `$"..."`, `+`-sammanslagning, `string.Format`) samt isoleringsbrott utanför `rules.sql_allowed_tags` (`sql_boundary`).
  - **Installation (`D:\.cargo\bin\`):** Både `nordarch.exe` (blixtsnabb Agent-CLI & server) och `nordarch-app.exe` (terminalfri Windows-appstartare med automatisk nedstängning) installerade (`0` byte på `C:\`).
  - **1-klicks förhandsvisning & utforskare:** `Byt projekt`-utforskaren visar enheter/mappar och märker ut både uppsatta projekt (`arch.json`) och övriga kodprojekt (`Förhandsvisning` — 0 filer skapas/ändras), samt förstgångsval av standardwebbläsare (`Edge` appfönster / `Chrome` appfönster / datorns standardwebbläsare).
  - **Skärpt polyglot-stöd & storskala:** Tre-stegs `init`-gruppering för Rust + C#/Avalonia + TS/JS + Python (`NordCivil` `1 752` källfiler → `30` tydliga klossar utan påtvingat fasadbrus) samt `SymbolRefIndex` för snabb kontrakts- och referensanalys.
- **Generalprovskvitton (100 % skrivskyddade, `0` ändrade filer i alla målrepon):**
  - **18A (`NorthImprove`, `24` källfiler):** `init` placerar `cli`/`dashboard`/`briefing` i `Gränssnitt` (`0` röda), UI `112,6 ms`.
  - **18B (`NordPillar`, `143` källfiler):** `world_core` kopplar `18` workspace-tester, skarp UI `293,6 ms`, `0` krascher/överlapp.
  - **18C (`NordCivil`, `6 784` totalfiler / `1 752` källfiler, `25` `.csproj`, `MangdaStudio.sln`):** `0` ändrade filer, `30` klossar, `0` överlapp/JS-fel, Dag 1-trend över `6` commits.
- **Verifiering & granskning:** `scripts/verify-release.ps1` (**GODKÄND 6/6**, `0` varningar, `OK 100 files · 11 blocks · 0 red · 0 yellow`), samtliga 3 UI E2E-skript (`test_ui_e2e_fas4_a.py`, `test_ui_e2e_fas4_b.py`, `test_ui_e2e.py`) gröna och dubbel oberoende granskning (`granska-kod` + `granska-funktion`) **GODKÄND (`0 P0, 0 P1`)**.

## Daglig användning (för produktägaren)
1. **Utan terminal:** Dubbelklicka på `nordarch-app.exe` (eller kör `scripts/install.ps1 -CreateShortcut` en gång för Startmeny-genväg).
2. **Med terminal / AI-agenter:** Kör `nordarch ui` i valfri kodmapp (öppnar som `Förhandsvisning` om `docs/arch.json` saknas), eller `nordarch setup --write` för att spara karta + AI-hook.
