# Överlämningslogg — NordArch

*Håll den här filen kort (10-sekundersblick) så varje ny session kommer rätt direkt.*

## Senaste status (2026-12-17)
- **Nuläge (`1 / 3` — Fas 3 · Etapp 10 klar · Klar för Etapp 11):**
  - Implementerade NordCivil-skärpning i ren Rust (0 nya crates): `.csproj` `<Using Include/Remove/Static/Alias />` och `.csproj`-scoping för `global using` (`src/scanner_cs_proj.rs`, `src/storage.rs`, `src/storage_scan.rs`, `src/storage_docs.rs`, `src/storage_git.rs`), `OBSERVED_SCANNER_VERSION = 5`.
  - Lade till skarp flerdels `partial`-hantering (`cs_partial`, `.axaml.cs`-huvudfilsprioritet, `cs_static_member` så ärvda static/global usings bara skapar kanter vid verklig användning, samt partial-expansion i `compute_impact` via `src/analyzer_path.rs`).
  - Lade till deterministisk Avalonia `.axaml`-skanner (`src/scanner_cs_axaml.rs`) för `x:Class`, `x:DataType`, `{x:Type}`, `{x:Static}` och `xmlns:` (`using:`/`clr-namespace:`) samt `nordarch init`-stöd (`src/analyzer_init.rs`, alla egna `src/`-/`ui/`-filer `<= 531` rader).
- **Senaste verifiering:**
  - **Release-kvitto (`verify-release.ps1`):** **GODKÄND (6/6)** (`clippy -D warnings` 0 varningar, **69/69** integrationstester gröna inkl. 3 nya disk-/Avalonia-tester i `tests/scanner_cs_avalonia_tests.rs`, `nordarch check --strict` -> `OK 60 files · 11 blocks · 0 red · 0 yellow`, alla 86 egna filer `<= 600` rader, 0 hemligheter/mojibake i 114 filer, Release CLI `--version` median `13.52 ms`).
  - **Verkligt CLI-röktest (temporär Avalonia/C#-mapp):** `init --write`, `check --strict` (`OK 9 filer · 4 klossar · 0 röda · 0 gula`), `impact` på `partial`-delfil (`MainWindow.axaml`, `GlobalUsings.cs`, `RoadCalc.cs` utan syskonbrus) och `focus app_views` (`facade=src/App.Views/MainWindow.axaml.cs`).
  - **Dubbel oberoende granskning (`granska-kod` + `granska-funktion`):** **GODKÄND (`0 P0, 0 P1`)**.

## Nästa steg (Fas 3 · Etapp 11)
1. **Fas 3 · Etapp 11 — Kontraktskort (publika signaturer & radnummer) och smartare AI-uppdrag (`2 / 3`):** Enligt [docs/MASTERPLAN.md](MASTERPLAN.md).
