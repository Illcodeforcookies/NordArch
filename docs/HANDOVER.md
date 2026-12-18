# Överlämningslogg — NordArch

*Håll den här filen kort (10-sekundersblick) så varje ny session kommer rätt direkt.*

## Senaste status (2026-12-18)
- **Nuläge (`2 / 3` — Etapp 19B klar + dubbelgranskad; nästa funktionsetapp följs av 3:1-städrunda):**
  - **Etapp 19B (Solklar projektväxlare, workspace-tester, smartare `init` & snabbare UI-start):** `#select-project` är nu alltid synlig uppe till vänster bredvid `NORDARCH` tillsammans med knappen `Byt projekt` + modal (auto-upptäcker syskonmappar med `docs/arch.json` och låter användaren klistra in valfri mapp), Rust/TS-workspace-tester under `crates/*/tests/` kopplas precist till sina klossar, `nordarch init` placerar `cli`/`dashboard` i `Gränssnitt` utan zonbrott, och UI-starten återanvänder sin boot-modell utan dubbel skanning.
  - **Etapp 19A (`711cd66`):** Dag 1-stöd i `nordarch trend` (lokal eller extern `--arch` mot Git-historiken) och rubriksäker, balanserad `format_brief`-budgetering.
  - **Etapp 17 (`D:\.cargo\bin\nordarch.exe`):** Installerad på `D:\.cargo\bin` (redan på `PATH`, `0` byte på `C:\`).
- **Senaste verifiering:**
  - **Release-kvitto (`verify-release.ps1`):** **GODKÄND (6/6)** (`clippy -D warnings` 0 varningar, alla Rust-testsviter gröna, `nordarch check --strict` -> `OK 97 files · 11 blocks · 0 red · 0 yellow`, alla 136 egna filer `<= 600` rader, 0 hemligheter/mojibake i 165 filer, Release CLI `--version` median `8,11 ms`, 0 `possibly_unused`).
  - **UI E2E-klicktester (`headless Edge 1440×800`):** Samtliga gröna inkl. projektväxlare/modal, singelprojekt-läge, ogiltig-mapp-fel och 500-noders stresstest (`2,10 ms` ramtid).
  - **Oberoende dubbel granskning (`granska-kod` + `granska-funktion`):** **GODKÄND (`0 P0, 0 P1`)**.

## Nästa steg (för produktägaren i vardagen)
1. Starta om `nordarch ui` i valfritt projekt och byt projekt direkt via `Byt projekt`-knappen eller rullgardinen uppe till vänster.
2. Välj om **Etapp 18C (`NordCivil` strikt skrivskyddat)** ska köras för att pröva C#/`.sln`/Avalonia skarpt innan utrullning (Etapp 20).
