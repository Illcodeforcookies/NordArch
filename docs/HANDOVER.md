# Överlämningslogg — NordArch

*Håll den här filen kort (10-sekundersblick) så varje ny session kommer rätt direkt.*

## Senaste status (2026-12-17)
- **Nuläge (`0 / 3` — Hela Masterplanen Fas 1–4 · Etapp 1–16 + avslutande 3:1-städrunda KLAR!):**
  - **Etapp 13 (Vardagsstart, Projektväxlare, `.sln` & 7 Färgteman):** `scripts/install.ps1` (1-klicks Windows `PATH`), `nordarch setup` (`--write` atomiskt för `arch.json`, `AGENTS.md`-block och stopp-hook), `.sln` + `<ProjectReference>`-stöd, UI-projektväxlare samt 7 teman med **Obsidian Charcoal** (`dark`) som standard och **Nordic Pine & Brass** (`nordic_pine`) m.fl. med användarsparat temaval.
  - **Etapp 14 (`nordarch brief`, Testkoppling & Cirkelklipp):** 1-anrops uppdrags-brief `nordarch brief <kloss|fil>`, deterministisk 4-signals testkoppling (visad i `brief`, `focus` och Klosskort) och *"Billigast att klippa cirkel"* i `check`, `brief` och Klosskort.
  - **Etapp 15 (Morgonfacket, Kloss-lärdomar & Dokumenthälsa):** Komplett **Inkorg / Morgonfack** i UI (`Inkorg N`) med `allow_duplicate` och `learning_add`, lokala `.md`-lärdomar (`docs/learnings/<kloss>.md`, Obsidian-vänliga, kopplade i Klosskort & `brief`) samt mjuka gula dokumenthälsotips (`orphan_doc`, `stale_doc_ref` — aldrig `Severity::Red` ens under `--strict`).
  - **Etapp 16 (Hälsotrend & PNG/SVG-export):** Skrivskyddad Git-hälsotrend (`nordarch trend`, `GET /api/trend`, inline SVG-sparkline & commit-kort i UI) samt 1-klicks kartexport (`nordarch export --format svg`, `GET /api/export.svg`, `PNG` & `SVG`-knappar i UI för alla 7 teman, 0 nya crates).
  - **Avslutande 3:1-städrunda (`3 / 3 -> 0 / 3`, 0 nya funktioner):** Slimmade `src/storage.rs` (`535 -> 430` rader via `storage_write.rs`) och `src/schema_types.rs` (`523 -> 345` rader via `schema_observed.rs`), nollade `possibly_unused` till **0 i samtliga 11 byggklossar** och lade till kanoniskt rotlås (`ensure_within_project_root`) i `src/storage_learnings.rs`.
- **Senaste verifiering:**
  - **Release-kvitto (`verify-release.ps1`):** **GODKÄND (6/6)** (`clippy -D warnings` 0 varningar, alla 21 Rust-testsviter gröna, `nordarch check --strict` -> `OK 97 files · 11 blocks · 0 red · 0 yellow`, alla 136 egna filer `<= 506` rader — alla `src/*.rs` `<= 500` rader, 0 hemligheter/mojibake i 164 filer, Release CLI `--version` median `6.15 ms`).
  - **UI E2E-klicktester (`headless Edge 1440×800`):** Samtliga **7/7** sviter gröna (`test_ui_e2e`, `lenses`, `contracts`, `live_refs`, `write`, `fas4_a`, `fas4_b`).
  - **Oberoende kodgranskning (`granska-kod`):** **GODKÄND (`0 P0, 0 P1`)**.

## Nästa steg (för produktägaren i vardagen)
1. Kör `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install.ps1` i `D:\Projects\NordArch` för att lägga senaste `nordarch.exe` direkt på Windows `PATH`.
2. Starta `nordarch ui` i valfritt projekt (eller välj **Nordic Pine & Brass** en gång i tema-menyn så följer temat automatiskt med över alla projekt).
3. Använd `nordarch setup --write --lang sv` i ett nytt eller befintligt projekt (t.ex. `NorthImprove`, `NordPillar` eller senare `NordCivil`) för att koppla in NordArch på några sekunder.
