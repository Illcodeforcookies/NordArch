# Överlämningslogg — NordArch

*Håll den här filen kort (10-sekundersblick) så varje ny session kommer rätt direkt.*

## Senaste status (2026-12-18)
- **Nuläge (`1 / 3` — Etapp 19A klar + granskad efter Fas 1–4):**
  - **Etapp 19A (Dag 1-stöd i `trend` & rubriksäker `brief`-budgetering):** `nordarch trend` / `/api/trend` utvärderar nu även projekt utan tidigare committad `docs/arch.json` skrivskyddat mot Git-historiken via lokal eller extern `--arch`-fil (`src/storage_trend.rs`, `src/storage_git.rs`), och `format_brief` (`src/agent_format_brief.rs`) lämnar aldrig nakna sektionsrubriker före trunkering samt rymmer både `MATRIS` och `KONTRAKT` inom `480` tokens på stora klossar (`analyzer`).
  - **Tidigare grund (Etapp 1–16):** Komplett Rust-kärna + byggfri Canvas-UI med 4 linser, 7 teman (*Obsidian Charcoal* standard), projektväxlare, `.sln`/`.csproj`/`.axaml`, `brief`, `api`, `refs`, testkoppling, cirkelklipp, Morgonfack, lärdomar, dokumenthälsa, hälsotrend och SVG/PNG-export.
- **Senaste verifiering:**
  - **Release-kvitto (`verify-release.ps1`):** **GODKÄND (6/6)** (`clippy -D warnings` 0 varningar, alla Rust-testsviter gröna inkl. nya Dag 1-`trend`- och `brief`-tester, `nordarch check --strict` -> `OK 97 files · 11 blocks · 0 red · 0 yellow`, alla 136 egna filer `<= 600` rader, 0 hemligheter/mojibake i 164 filer, Release CLI `--version` median `7.38 ms`, 0 `possibly_unused`).
  - **Oberoende dubbel granskning (`granska-kod` + `granska-funktion`):** **GODKÄND (`0 P0, 0 P1`)**.

## Nästa steg (för produktägaren i vardagen)
1. **Etapp 17 (`install.ps1`):** Kör `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install.ps1 -SkipBuild` för att lägga senaste `nordarch.exe` direkt på `D:\.cargo\bin\nordarch.exe` (redan på `PATH`, 0 byte på `C:\`).
2. **Etapp 18A + 18B (parallella skrivskyddade generalprov):** Kör `target/generalprov_18/run_probe.py` mot `NorthImprove` och `NordPillar` med riktiga Edge-skärmdumpar (`NordCivil` hålls fortsatt orört tills rapporten granskats).
