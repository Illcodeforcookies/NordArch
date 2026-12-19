# ONE-PAGE 01: Systemets Planritning, Filkontrakt & Arkitektur
**Projekt:** NordArch (Fas 1) | **Datum:** 2026-12-17 | **Status:** Låst ritning *(0 rader kod skrivna)*

---

## 1. En sanning, fyra skrivägare (Ägarskaps-split = 0 worktree-krockar)

```text
  [DU I UI:t] ──(4 snabbknappar: atomisk patch)──┐
                                                 ▼
                                    ┌─────────────────────────┐
                                    │   docs/arch.json        │  ← ENDA SANNINGEN (bara Avsikt & Regler)
                                    │   (0 pixlar, 0 radtal)  │     Läses av: UI, Agent-CLI, Tester, Hooks
                                    └────────────┬────────────┘
            ┌────────────────────────────────────┼────────────────────────────────────┐
            ▼                                    ▼                                    ▼
 ┌───────────────────────┐        ┌──────────────────────────┐        ┌──────────────────────────────┐
 │ docs/arch.layout.json │        │ .nordarch/observed.json  │        │ .nordarch/proposals/*.json   │
 │ Ägare: Bara UI        │        │ Ägare: Bara Kodskanner   │        │ Ägare: Parallella AI-agenter │
 │ Innehåll: Kvarters-XY │        │ Innehåll: Filer, rader,  │        │ Innehåll: Förslag på nya     │
 │ & tema (AI läser EJ!) │        │ faktiska importer        │        │ klossar/kantfall (worktrees) │
 │ I Git: Valfri         │        │ I Git: NEJ (cache)       │        │ I Git: NEJ → Gult Morgonfack │
 └───────────────────────┘        └──────────────────────────┘        └──────────────────────────────┘
```

| Fil | Enda skrivägare | Vad den innehåller | AI läser? | Radera utan dataförlust? |
| :--- | :--- | :--- | :--- | :--- |
| **`docs/arch.json`** | `nordarch` (atomisk patch via godkänt beslut) | Zoner, sidovärldsregler, byggklossar, flöden, kantfall | **Ja** (via CLI, 60–250 t) | Nej (versioneras i Git) |
| **`docs/arch.layout.json`** | UI:t (när du drar kvarter eller byter tema) | 5–10 kvarterspositioner, vikta grupper, tema | **Aldrig (0 tokens)** | **Ja** (deterministisk auto-stadsplan) |
| **`.nordarch/observed.json`** | Kodskannern (git-ignorerad lokal cache) | Faktiska filer, radantal, AST-importer, symboler | **Aldrig direkt** | **Ja** (byggs om på < 50 ms) |
| **`.nordarch/proposals/*.json`** | AI-agenter i sandlåda/worktree | Förslag till morgonens gula drift-inkorg | Bara egna förslag | **Ja** (rensas vid beslut) |

---

## 2. Minimalt schema för `docs/arch.json` *(ritat på riktiga `NorthImprove`)*

> **Noll dubbeldata:** `blocks` *är* både kartans rutor (Nivå 2) och Byggkloss-kartan. Under skalet kontrollerar motorn alltid **varje enskild fil** (0 skencirklar).

```json
{
  "schema_version": 1,
  "meta": { "project": "NorthImprove", "languages": ["python"], "roots": ["src/northimprove"] },
  "rules": {
    "max_file_lines": 600,
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine",
    "forbid_tag_deps": [
      { "from_tag": "pure", "to_tags": ["io", "git", "shell", "ui"], "reason": "Ren kärnlogik får aldrig dra in sidovärld." }
    ]
  },
  "zones": [
    { "id": "foundation", "name": "Grundplatta",      "layer": 0, "allowed_deps": [],                               "display": "bus" },
    { "id": "analysis",   "name": "Analys & Grindar", "layer": 1, "allowed_deps": ["foundation"] },
    { "id": "sandbox",    "name": "Sandlåda & Git",   "layer": 1, "allowed_deps": ["foundation", "analysis"] },
    { "id": "interface",  "name": "Gränssnitt",       "layer": 2, "allowed_deps": ["foundation", "analysis", "sandbox"] }
  ],
  "blocks": [
    { "id": "model",  "zone": "foundation", "status": "active", "tags": ["pure", "hub"],
      "summary": "Datakontrakt och kompassregler.", "paths": ["src/northimprove/validation.py", "src/northimprove/*model.py"],
      "facade": "src/northimprove/model.py", "symbols": ["Compass", "ExperimentNode", "MetricRule"] },
    { "id": "gates",  "zone": "analysis",   "status": "active", "tags": ["pure"],
      "summary": "Flodtest, cirkelvakt och facit-grind.", "paths": ["src/northimprove/gates.py"],
      "symbols": ["evaluate_river_test", "check_anti_loop", "decide_outcome"] },
    { "id": "runner", "zone": "sandbox",    "status": "active", "tags": ["io", "git", "shell"],
      "summary": "Sandlådelivscykel och experimentkörning.", "paths": ["src/northimprove/runner*.py"],
      "facade": "src/northimprove/runner.py", "symbols": ["start_experiment_sandbox", "conclude_experiment"] },
    { "id": "dashboard", "zone": "interface", "status": "active", "tags": ["ui"],
      "summary": "Fristående HTML-dashboard + mall.", "paths": ["src/northimprove/dashboard*.py"],
      "facade": "src/northimprove/dashboard.py" }
  ],
  "flows": [
    { "id": "conclude_exp", "name": "Utvärdera & avsluta sandlåda", "trigger": "northimprove conclude", "budget_ms": 2000,
      "steps": [
        { "block": "runner", "action": "Mät koddiff & kör facit", "budget_ms": 1500 },
        { "block": "gates",  "action": "Flodtest + Cirkelvakt",   "budget_ms": 50 }
      ] }
  ],
  "matrices": [
    { "id": "sandbox_edges", "name": "Sandlåda — kantfall", "rows": ["Krasch mitt i körning", "Fil > 600 rader"],
      "cols": ["Worktree ren", "Osparade ändringar"],
      "cells": { "0:0": { "expect": "Atomisk lagring före cleanup", "owner": "runner", "test": "test_runner.py" } } }
  ]
}
```
*Skalning 80 → 500+ noder:* Valfritt toppfält `"includes": ["docs/arch/core.json", ...]` låter varje zon bo i egen fil i stora projekt utan att motorn eller UI:t ändras.

---

## 3. Acyklisk intern arkitektur för `nordarch.exe` *(Spår A: Rust-kärna + byggfri HTML5-vy)*

```text
  [ui/ — Byggfri HTML5 Canvas + CSS + ES-moduler (0 Node.js, 0 Electron, inbäddad i .exe)]
                                         ▲  HTTP + JSON + SSE (127.0.0.1)
                                         │
                        ┌────────────────┴────────────────┐
                        │           main (CLI)            │  ← Tunt kommandoskal (0 logik)
                        └────────┬───────────────┬────────┘
                                 ▼               ▼
                      ┌──────────────┐   ┌──────────────┐
                      │ local_server │   │ agent_format │  ← Kompakt radtext + --max-tokens
                      └──────┬───────┘   └──────┬───────┘
                             │                  │
                    ┌────────┼────────┬─────────┘
                    ▼        ▼        ▼
             ┌─────────┐ ┌────────────────┐
             │ storage │ │    analyzer    │  ← Filgraf, DFS-cirklar, zon/fasad/tagg, transitiv reduktion, impact
             └────┬────┘ └───┬────────┬───┘
                  │          ▼        ▼
                  │   ┌────────────┐ ┌────────────┐
                  │   │ scanner_py │ │ scanner_rs │  ← Ren Rust-AST (inga regex-gissningar!)
                  │   └─────┬──────┘ └─────┬──────┘
                  └─────────┴──────┬───────┘
                                   ▼
                            ┌────────────┐
                            │   schema   │  ← Datamodell & deterministisk sortering (0 interna deps)
                            └────────────┘
```

### Verifierad licensbudget *(100 % MIT / Apache-2.0 — 0 GPL/LGPL/EPL, 0 C-kompilator, 0 Node.js)*
- **Serialisering & filval:** `serde`, `serde_json` *(MIT/Apache-2.0)* · `walkdir`, `globset` *(MIT/Unlicense)*
- **Exakta AST-skannrar (ren Rust):** `syn` *(MIT/Apache-2.0 — Rust `mod`/`use`/`pub use`/`#[cfg(test)]`)* · `rustpython-parser` *(MIT — Python AST)*
- **Lokal UI-server:** `tiny_http` *(MIT/Apache-2.0 — öppnar `msedge.exe --app=http://127.0.0.1:<port>` som eget rent Windows-fönster)*
- **Skikt-/kvarterslayout:** Egen liten deterministisk modul i `analyzer`/`ui` *(undviker EPL-licenserna i ELK och Graphviz)*.
