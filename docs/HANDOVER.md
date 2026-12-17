# Överlämningslogg — NordArch

*Håll den här filen kort (10-sekundersblick) så varje ny session kommer rätt direkt.*

## Senaste status (2026-12-17)
- **Nuläge (`2 / 3` — Fas 3 · Etapp 11 klar · Klar för Etapp 12):**
  - Lade till deterministisk extraktion av publika kontrakt i Python (`src/scanner_py_contracts.rs`), Rust (`src/scanner_rs_contracts.rs` med `proc-macro2` `span-locations`, `0` nya crates i `Cargo.lock`), C# (`src/scanner_cs_contracts.rs` + byte-offsets i `src/scanner_cs_lexer.rs`) och TS/JS (`src/scanner_ts_contracts.rs`), med delad signatur-/doc-/radindexmotor i `src/schema_contracts.rs` och `OBSERVED_SCANNER_VERSION = 6`.
  - Lade till riktat kommando `nordarch api <kloss|fil>` (`src/analyzer_api.rs`, `format_api` i `src/agent_format_lenses.rs`, `src/main.rs`) med `--max-tokens`, `--json`, `--lang sv|en` och skrivskyddad `--root`, medan `nordarch focus` och Stadsplanen hålls rena.
  - Lade till `GET /api/contracts?target=<id>&neighbors=1` (`src/local_server_api.rs`) + Kontraktsflik i Klosskortet (`ui/contracts.js`, `ui/panel.js`, `ui/app.js`, live-filter, `contract_count` på `UiBlock`) samt smartare *"Kopiera AI-uppdrag"* (`ui/prompt.js`) med valfri kryssruta för grannkloss-kontrakt, röda/gula kantfall och obligatorisk läsregel.
- **Senaste verifiering:**
  - **Release-kvitto (`verify-release.ps1`):** **GODKÄND (6/6)** (`clippy -D warnings` 0 varningar, alla Rust-tester inkl. 6 nya kontrakt-/API-tester i `tests/contracts_and_api_tests.rs` gröna, `nordarch check --strict` -> `OK 67 files · 11 blocks · 0 red · 0 yellow`, alla 95 egna filer `<= 600` rader, 0 hemligheter/mojibake i 123 skannade filer, Release CLI `api schema` median `45.91 ms` `< 50 ms`).
  - **UI E2E-klicktester (`headless Edge 1440×800`):** Samtliga 4 sviter gröna (`scripts/test_ui_e2e_contracts.py`, `test_ui_e2e.py`, `test_ui_e2e_lenses.py`, `test_ui_e2e_write.py`).
  - **Dubbel oberoende granskning (`granska-kod` + `granska-funktion`):** **GODKÄND (`0 P0, 0 P1`)**.

## Nästa steg (Fas 3 · Etapp 12)
1. **Fas 3 · Etapp 12 — Symbol-referenser, mjuka kvalitetstips, live-UI & 1-klicks `fil:rad` (`3 / 3` -> följs av 3:1-städrunda):** Enligt [docs/MASTERPLAN.md](MASTERPLAN.md).
