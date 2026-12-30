<div align="center">

<img src="ui/favicon.svg" width="84" height="84" alt="NordArch logo" />

# NordArch

**A deterministic one-page city map for humans and fast architectural rails for AI agents — powered by a single source of truth.**

[![Version](https://img.shields.io/badge/release-v2.0.0-d9a441?style=flat-square)](https://github.com/Illcodeforcookies/NordArch/releases)
[![Pure Rust](https://img.shields.io/badge/built%20with-Pure%20Rust-1b1e23?style=flat-square&logo=rust)](Cargo.toml)
[![Zero Node/Electron](https://img.shields.io/badge/UI-Canvas%20%C2%B7%20Zero%20Node%2FElectron-3b82f6?style=flat-square)](ui/index.html)
[![CLI Speed](https://img.shields.io/badge/CLI%20startup-~6.6%20ms-22c55e?style=flat-square)](#performance--design-principles)
[![Languages](https://img.shields.io/badge/AST-Rust%20%C2%B7%20TS%2FJS%20%C2%B7%20Python%20%C2%B7%20C%23%20%C2%B7%20SQL-64748b?style=flat-square)](#supported-languages--deep-analysis)
[![License](https://img.shields.io/badge/license-FSL--1.1--MIT-8b92a3?style=flat-square)](LICENSE)

*English · [Svenska](README.sv.md)*

[Quick Start](#quick-start-60-seconds) · [Visual Tour](#visual-tour--nordarch-20) · [AI Agent Setup](#ai-agent-setup) · [Pro Rules](templates/agent-starter/README.md) · [The 5-Step Loop](#the-5-step-ai-agent-loop) · [CLI Reference](#complete-cli-reference) · [File Ownership](#file-structure--ownership)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshot-map.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshot-map-light.png" />
  <img alt="NordArch 2.0 City Plan overview" src="docs/assets/screenshot-map.png" width="100%" />
</picture>

</div>

---

## Why NordArch?

AI coding agents are fast — and notorious for silently breaking your architecture. Without a shared map, they burn thousands of tokens grepping random files, touch blocks outside their task, introduce circular imports, and break public contracts.

**NordArch 2.0** scans your repository locally and checks reality against one small, machine-readable file: **`docs/arch.json`**. Both humans and AI agents read the exact same truth.

| Without NordArch | With NordArch 2.0 |
| :--- | :--- |
| Agents grep dozens of files every turn | **`nordarch task` & `nordarch brief`** return exact blocks, contracts, docs, learnings, and tests in milliseconds |
| Changes spill into unrelated modules | **`mission` lock** defines allowed blocks/paths and blocks scope drift, breaking contracts, and new red violations |
| Architectural mistakes are caught after editing | **`whatif`** simulates moving a block or adding an edge in memory — **zero disk writes** |
| Hairball graphs nobody understands | Calm **3-mode desktop UI** (**Map · Approve · Next steps**) in pure HTML5 Canvas, zero Node.js and zero Electron |
| Slow repeat reviews across Git history | **Commit-cached Git analysis** speeds up `review`, `diff`, and `heat` by **4.8×–11.3×** |
| Silent architectural decay over time | **`review --strict`**, **`dupes`**, **`hotspots`**, **`heat`**, **`state`**, **`cleanup`**, and **`plan`** catch drift early |
| Reinvented helper functions across blocks | **`nordarch dupes`** flags copied, renamed, and structurally rewritten functions in Rust, Python, C#, and TS/JS in milliseconds — locally and deterministically |

---

## Visual Tour — NordArch 2.0

NordArch 2.0 strips the interface down to a calm **10-second overview** organized into three clear modes: **Map** (understand & simulate), **Approve** (review changes, ghost diff, Morning Inbox & Mission Lock), and **Next steps** (action plan, risk radar, change heat, cleanup, implicit state, dataflow & trend). It also includes a **Portfolio** view across local projects, **7 built-in themes** (*Obsidian Charcoal*, *Nordic Paper*, *Nordic Pine*, *Nordic Slate*, *Nordic Blueprint*, *High Contrast*, *Colorblind-safe*), 1-click read-only folder preview, and **PNG / SVG** export.

| Live Flows & Step Budgets | Zero-Disk What-If Simulator |
| :---: | :---: |
| ![NordArch live flow overlay with step badges and timing budget](docs/assets/screenshot-flows.png) | ![NordArch zero-disk What-If simulator flagging cycles and red violations](docs/assets/screenshot-whatif.png) |
| Numbered steps (`1 → 2 → 3 → 4`), edge timing pills, and planned-vs-actual budget banner directly on the city map. | Test adding an edge (`schema → analyzer`) or moving a block before writing a line of code: `ΔR +26`, `25 new cycles`, affected tests. |

| Approve Mode · Mission Lock | Change Heat & Hidden Git Couplings |
| :---: | :---: |
| ![NordArch Approve mode with Mission Lock scope guard](docs/assets/screenshot-mission.png) | ![NordArch Change Heat and hidden Git couplings](docs/assets/screenshot-heat.png) |
| Lock allowed blocks, forbid breaking contracts or new red findings, and review out-of-scope edits before merging. | Spot hot blocks (30/90 days) and pairs that co-change in Git with **no** direct code dependency — plus 1-click AI investigation prompts. |

| Risk Radar · Hotspots | Nordic Paper Light & 7 Themes |
| :---: | :---: |
| ![NordArch Risk Radar ranking hotspots](docs/assets/screenshot-hotspots.png) | ![NordArch Nordic Paper light theme](docs/assets/screenshot-map-light.png) |
| Deterministically rank where the next hour pays off most by combining heat, blast radius, block size, test gaps, and findings. | Crisp light and dark themes (*Obsidian Charcoal*, *Nordic Paper*, *Nordic Pine*, *Nordic Slate*, *Nordic Blueprint*, *High Contrast*, *Colorblind-safe*). |

---

## Quick Start (60 Seconds)

### Option 1 — Windows Installer or Portable ZIP (no Rust required)
Download **2.0.0** from **GitHub Releases**:
- **`NordArch-Setup-2.0.0-x64.exe`** — Standard installer (Swedish/English, custom folder, Start Menu shortcut, optional `PATH`, clean uninstall).
- **`NordArch-2.0.0-win-x64-portable.zip`** — Standalone portable bundle with `install-portable.ps1` and `uninstall-portable.ps1`.
- **`SHA256SUMS.txt`** — SHA-256 checksums for verifying the downloads.

### Option 2 — Build from source
Requires [Rust](https://www.rust-lang.org/) (no C compiler, no Node.js, no Electron):

```powershell
cargo install --path .
```

This installs two binaries:
- **`nordarch`** — Fast Agent CLI and local web server.
- **`nordarch-app`** — Terminal-free desktop launcher for Windows.

### Open your first project in 10 seconds
```powershell
# Preview any codebase read-only (writes 0 files)
cd path\to\your-project
nordarch ui

# Or double-click nordarch-app.exe (create a Start Menu shortcut once via scripts/install.ps1 -CreateShortcut)
```

---

## AI Agent Setup

Give **every** AI coding agent instant architectural awareness, strict scope rails, and persistent repo memory — in under a minute.

### Step 1 — Bootstrap your repository (1 command)
```powershell
# 1. Dry-run preview (writes 0 files)
nordarch setup

# 2. Generate docs/arch.json, AGENTS.md rule block, and check hook
nordarch setup --write

# 3. Verify everything is green
nordarch check --strict
```
*(Need only `docs/arch.json` without hooks or agent rules? Run `nordarch init --write`. Add `--lang sv` for Swedish CLI output.)*

### Step 2 — Connect your AI coding tool

| Tool | Where to put the rule block | Recommended hook / gate |
| :--- | :--- | :--- |
| **Claude Code** | `CLAUDE.md` (paste block below or reference `@AGENTS.md`) | Stop hook or PreToolUse/Bash calling `nordarch check --strict` and `nordarch review --base main --strict` |
| **Cursor** | `AGENTS.md` or `.cursor/rules/nordarch.mdc` | Pre-commit / task runner running `check --strict` + `review --strict` |
| **Antigravity / Codex / Windsurf** | `AGENTS.md` (repository root) | Stop hook or pre-commit running `check --strict` + `review --strict` |
| **GitHub Copilot** | `.github/copilot-instructions.md` | GitHub Actions PR gate (snippet in Step 5) |
| **Any CI / Team Repo** | `AGENTS.md` + `docs/arch.json` | Git `pre-commit` hook + CI workflow (exit code `0`/`1`) |

### Step 3 — Copy-paste `AGENTS.md` / `CLAUDE.md` rule block

```markdown
## Architecture & Low-Token Navigation (NordArch)
- Before reading multiple source files or adding dependencies, query `nordarch` first:
  - Start a task (blocks, contracts, docs, tests): `nordarch task "<query>" [--limit N]`
  - Compact architecture map: `nordarch overview`
  - One-call block brief (rules, contracts, learnings, tests, gaps, cycle cuts): `nordarch brief <block|file>`
  - Block details / public signatures / callers: `nordarch focus <block>` | `nordarch api <block|file>` | `nordarch refs <symbol>`
  - Check blast radius, legality & exact symbols: `nordarch impact <block>` | `nordarch path <A> <B>` | `nordarch why <A> <B>`
  - Active mission lock (scope guard): `nordarch mission start|show|check|clear`
  - Simulate before editing (zero disk writes): `nordarch whatif move <block> <zone>` | `nordarch whatif edge <A> <B>`
  - Prioritized fixes & block splitting: `nordarch plan [--limit N]` | `nordarch split <block> [--groups N]`
  - Deep checks: `nordarch dataflow` | `nordarch state [--pure]` | `nordarch cleanup` | `nordarch hotspots` | `nordarch heat [--days 30|90]`
  - Duplicate detection (local, Layer 1): `nordarch dupes [--file <file>] [--base main] [--strict]` *(exceptions: `nordarch dupes allow|restore <key>`)*
  - Flows, edge cases, Git diff & trend: `nordarch flow [id]` | `nordarch matrix --gaps` | `nordarch diff --base main --strict` | `nordarch trend`
  - Propose rules without editing `docs/arch.json`: `nordarch proposal add learning <block> --rule "..."`
  - Exclude third-party/generated paths only: `nordarch exclude add|remove <glob>` *(never hide issues in your own code)*
- Always read the actual source files you modify before editing — summaries never replace source code.
- Before finishing or committing, `nordarch check --strict` and `nordarch review --base main --strict` must pass (exit 0).
```

*(A bilingual Swedish + English version with PowerShell and POSIX snippets lives in [docs/AGENT_SETUP.md](docs/AGENT_SETUP.md).)*

### Step 4 — The 5-Step AI Agent Loop

```mermaid
flowchart LR
    T["1. task\nFind exact blocks & tests"] --> M["2. mission start\nLock scope & rules"]
    M --> W["3. whatif\nSimulate before editing"]
    W --> E["4. Edit & brief\nRead source files, stay small"]
    E --> G["5. check + review\nVerify 0 red & 0 breaking"]
```

Real, unedited output captured from **NordArch 2.0.0** analyzing itself:

**1. Start a task (`nordarch task`)** — instant target blocks, contracts, docs, and tests:
```text
$ nordarch task "whatif" --limit 3
TASK "whatif": CONFIDENT | blocks=3 files=18 docs=10 tests=31
BLOCKS (3):
- analyzer (p=23, L1 analysis) [contract:simulate_whatif, file:analyzer_whatif.rs, symbol:simulate_whatif]
- agent_format (p=16, L1 adapters) [contract:format_whatif, symbol:format_whatif]
- ui (p=5, L2 interface) [contract:runWhatifSimulation]
KEY FILES: analyzer.rs, analyzer_whatif.rs, analyzer_api.rs, analyzer_brief.rs, analyzer_cleanup.rs, analyzer_cycle_cut.rs, (+12)
NEIGHBORS: agent_format(6), analyzer(6), local_server(6), main(0), schema(6), storage(6)
... (+2 more; use --json)
```
*(When a query is vague or tied, NordArch explicitly warns `AMBIGUOUS` instead of letting an agent guess blindly.)*

**2. Lock the mission scope (`nordarch mission start`)** — breaking contracts and new red violations are forbidden by default:
```powershell
nordarch mission start --title "Add CSV export" --blocks analyzer,agent_format --forbid-new-edges-out
```
*(Run `nordarch mission check` anytime; it exits `1` if the agent edits outside scope, breaks a contract, adds a new red violation, or introduces an outgoing edge. Run `nordarch mission clear` when finished. Relax defaults only explicitly with `--allow-breaking` or `--allow-new-red`.)*

**3. Simulate before editing (`nordarch whatif`)** — zero disk writes:
```text
$ nordarch whatif edge schema analyzer
WHATIF FAIL · ΔR +26 · ΔY +0 · 25 new cycles
Add edge 'schema' -> 'analyzer': ΔR +26, ΔY +0, 25 new cycles
AFFECTED BLOCKS: agent_format, analyzer, local_server, main, scanner_cs, scanner_py, scanner_rs, scanner_sql, (+3)
AFFECTED TESTS: tests/agent_format_tests.rs, tests/analyzer_edge_tests.rs, tests/analyzer_layout_tests.rs, tests/analyzer_tests.rs, tests/architecture_guard_tests.rs, tests/brief_tests_cycle_cut_tests.rs, (+31)
NEW CYCLE: src/analyzer.rs -> src/analyzer_dataflow.rs -> src/schema.rs -> src/analyzer.rs
... (+50 more; use --json)
```

**4. Edit cleanly using `nordarch brief <block>`** — one call gives rules, neighbor contracts, learnings, linked tests, matrix gaps, and cycle cuts, then read the actual source files you modify.

**5. Verify before commit (`nordarch check --strict` & `nordarch review`)**:
```text
$ nordarch check --strict
OK 168 files · 12 blocks · 0 red · 0 yellow

$ nordarch review --base HEAD~1
REVIEW vs HEAD~1: WARN | breaking=0 changed=0 added=1 · +R=0 +Y=0 +viol_edge=0 · untested=1
CONTRACT CHANGES (1):
- [ADDED] schema slugify_mission_id (added) schema_v2.rs
AFFECTED TESTS (5):
- agent_format: agent_format_tests.rs, brief_tests_cycle_cut_tests.rs, cleanup_tests.rs, contracts_and_api_tests.rs, (+11)
- analyzer: analyzer_tests.rs, agent_format_tests.rs, analyzer_edge_tests.rs, analyzer_layout_tests.rs, (+27)
- local_server: cleanup_tests.rs, contracts_and_api_tests.rs, edge_why_tests.rs, exclude_paths_tests.rs, (+9)
... (+3 more; nordarch review --json)
```

### Step 5 — Automatic Guardrails (Hooks & CI)

**PowerShell (Windows stop hook or release script):**
```powershell
& nordarch check --strict; if ($LASTEXITCODE -ne 0) { throw "Architecture check failed!" }
& nordarch review --base main --strict; if ($LASTEXITCODE -ne 0) { throw "Delivery/contract review blocked!" }
```

**POSIX / Git `pre-commit` hook:**
```sh
#!/usr/bin/env sh
set -e
nordarch check --strict
nordarch review --base main --strict
```

<details>
<summary><strong>GitHub Actions PR Gate (click to expand)</strong></summary>

```yaml
name: Architecture Gate
on: [pull_request]
jobs:
  nordarch:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      # Install or cache your prebuilt nordarch binary, then:
      - run: nordarch check --strict
      - run: nordarch review --base origin/main --strict
```

</details>

### Step 6 — Persistent AI Memory Without Token Bloat
No vector databases, no SaaS lock-in, no giant prompt dumps — just plain Markdown in your repo:
1. **`docs/HANDOVER.md`:** Keep one short 10-second status file (current state, latest verification, next step) and index it under `docs[]` in `docs/arch.json` so every new chat starts oriented.
2. **Block Learnings via the Morning Inbox:** When an agent uncovers a subtle invariant or pitfall, it proposes a rule without mutating `docs/arch.json`:
   ```powershell
   nordarch proposal add learning <block> --rule "Short rule or invariant to remember."
   ```
   Approve it with one click in **Approve → Inbox** inside the UI. NordArch writes it to `docs/learnings/<block>.md` and **automatically includes it** in every future `nordarch brief <block>` call.
3. **Principle:** *Agents propose — humans approve.*

### Step 7 — Ready-to-Use Day-1 Pro Agent Rules (`templates/agent-starter/`)
Starting a new project and want battle-tested engineering guardrails from Day 1? Copy our sanitized, project-agnostic **[Day-1 Pro Agent Starter Kit](templates/agent-starter/README.md)** ([`arch.starter.json`](templates/agent-starter/arch.starter.json) · [English](templates/agent-starter/en/) · [Svenska](templates/agent-starter/sv/) · [Hooks](templates/agent-starter/hooks/)) straight into your repo:
- **Ready blueprint & rolling docs:** starter `arch.starter.json` (`foundation → core → adapters → interface`, flow budget, edge-case matrix) plus `MASTERPLAN.md`, `HANDOVER.md`, and `DECISIONS.md` with rolling size caps (`≤ 38–45 KB`).
- **Clean Day-1 structure & zero hacks:** `Features/<Feature>/` folders with zero sibling cross-imports, max 40 files/folder, max 40 public members per ViewModel/Controller, soft **600** / hard **800** line limits (no ping-pong `*Ops` splits), zero `_suppress*` / `_isUpdating*` flags, and zero empty `catch` blocks.
- **Plug-and-play hooks (`hooks.json`):** git safety guard (blocks force-push, `--no-verify`, direct push to `main`, secret commits), fail-closed `nordarch` commit gate (PowerShell `-HookMode` + POSIX), file-size warning, and full-file write guard.
- **Double independent review & kickoff prompts:** Code Reviewer (*Big-Picture Debt* P1 gate) + Functional/Visual Reviewer (6 questions on `1440×800 px` screenshots), **3:1 cleanup rhythm**, and 4 copy-paste Day-1 prompts.

---

## Supported Languages & Deep Analysis

Every scanner is written in **pure Rust** with zero external runtime dependencies:

| Language / Format | What NordArch extracts |
| :--- | :--- |
| **Rust** (`syn`) | Modules, imports, public contracts, signatures, line numbers, cross-file refs, tests, implicit state, duplicate function fingerprints |
| **TypeScript / JavaScript** (`oxc_parser`) | ESM/CommonJS imports, exports, signatures, cross-file refs, implicit state, duplicate function fingerprints |
| **Python** (`rustpython-parser`) | Imports (including PEP 701 f-strings & relative imports), functions/classes, contracts, tests, implicit state, duplicate function fingerprints |
| **C# & Avalonia** (`.sln`, `.csproj`, `.cs`, `.axaml`) | Solution/project grouping, namespaces, `using` edges, SQL boundary guards, `.axaml` binding hints, duplicate function fingerprints |
| **SQL** (SQLite / PostgreSQL) | Table reads (`sql_read::`), writes (`sql_write::`), references (`sql_ref::`), and multi-writer detection (`dataflow`) |

---

## Complete CLI Reference

All commands support `--json`, `--lang sv|en` (default: `en`), `--max-tokens <N>`, and read-only `--root <dir>`.

| Category | Commands |
| :--- | :--- |
| **Start & Map** | `init [--write] [--force]` · `setup [--write] [--force]` · `check [--strict]` · `overview [--zone <id>]` · `find <query>` · `focus <block\|file>` · `export [--format svg] [--out <file>]` |
| **AI Rails (2.0)** | `task "<query>" [--limit N]` · `brief <block\|file>` · `mission start\|show\|check\|clear` · `plan [--limit N]` |
| **Contracts & Navigation** | `api <block\|file>` · `refs <symbol>` · `impact <block\|file>` · `path <A> <B>` · `why <A> <B>` · `flow [id]` · `matrix [id\|block] [--gaps]` |
| **Deep Analysis (2.0)** | `whatif move <block> <zone>` · `whatif edge <A> <B>` · `split <block> [--groups N]` · `dataflow` · `state [block] [--kind global\|env\|flags\|all] [--pure] [--strict]` |
| **Git Guards & Quality** | `review [--base <ref>] [--strict]` · `dupes [--file F] [--base R] [--threshold 0.85] [--strict] [allow\|restore <k>]` · `diff [--base <ref>] [--strict]` · `heat [--days 30\|90]` · `hotspots [--days N]` · `cleanup [block] [allow\|restore <k>]` · `trend [--limit N]` |
| **Mutations & UI** | `block add\|update ...` · `drift approve\|reject ...` · `exclude add\|remove <glob>` · `matrix set ...` · `proposal add ...` · `ui [--port N] [--no-open]` |

**Useful flags:** `--root <dir>` (external folders are read-only unless `--cache` is given), `--arch <file>`, `--cache <file>`, `--no-cache`, `--layout <file>`, `--base <ref>`, `--file <path>`, `--threshold <0..1>`, `--zone <id>`, `--days <N>`, `--min-commits <N>`, `--limit <N>`, `--groups <2–4>`, `--title`, `--blocks`, `--paths`, `--forbid-new-edges-out`, `--allow-breaking`, `--allow-new-red`, `--strict`, `--json`, `--lang sv|en`, `--version`.

<details>
<summary><strong>Excluding third-party or generated code (<code>meta.exclude_paths</code>)</strong></summary>

Ignore vendored libraries or generated folders without losing automatic drift detection for the rest of your codebase:

```json
{
  "meta": {
    "roots": ["src"],
    "exclude_paths": ["src/ThirdParty/**", "vendor/**"]
  }
}
```

> **Rule:** `exclude_paths` is strictly for imported third-party libraries or generated code. Developers and AI agents must **never** use it to hide cycles, line-limit violations, or other architecture issues in your own code.

Manage exclusions via `nordarch exclude add|remove <glob>` or directly in the UI (**Overview → Excluded paths**, or 1-click **Exclude folder** in the Inbox).

</details>

---

## File Structure & Ownership

NordArch cleanly separates architectural intent, personal layout, and rebuildable caches:

| File / Folder | Tracked in Git? | Purpose |
| :--- | :--- | :--- |
| `docs/arch.json` | Yes | Single source of truth for zones, rules, blocks, flows, docs, and edge cases. |
| `docs/learnings/*.md` | Yes | Human-approved block rules automatically fed into `nordarch brief <block>`. |
| `docs/arch.layout.json` | Optional | District positions, collapsed groups, and theme. Safe to delete anytime. |
| `.nordarch/observed.json` | No (gitignored) | Incremental AST scanner cache (rebuilt automatically in milliseconds). |
| `.nordarch/git_cache/` | No (gitignored) | Per-commit Git scan cache (speeds up `review`, `diff`, and `heat`). |
| `.nordarch/mission.json` | No (gitignored) | Active Mission Lock scope & rules for the current task. |
| `.nordarch/perf.json` | No (gitignored) | Optional actual flow timings shown beside planned step budgets. |
| `.nordarch/proposals/*.json` | No (gitignored) | Pending AI proposals waiting for 1-click review in the Morning Inbox. |

More technical details: [docs/ARKITEKTUR.md](docs/ARKITEKTUR.md) *(Swedish)*.

---

## Performance & Design Principles

- **Fast & lightweight:** **~6.6 ms** median release CLI startup (`nordarch --version`), **~26 ms** warm whole-repo duplicate check (`nordarch dupes`), and **~19 ms** single-file `dupes --file`. Pure Rust binary + zero-build HTML5 Canvas UI with unified SV/EN catalogs (`locales/*.json`) — **no Node.js, no Electron, no background database**.
- **Cached Git history:** Commit-keyed caching speeds up repeat `review` / `diff` / `heat` checks by **4.8×–11.3×**.
- **Strict self-governance:** NordArch checks its own architecture on every release — **168 source files**, **12 blocks**, **0 red**, **0 yellow**, **0 cycles**, **0 unused cleanup items**, and every source/UI/test/script file **≤ 600 lines**.
- **100% local & read-only by default:** Preview any code folder safely without touching a single file inside it.

---

## Development & Verification

```powershell
# Zero-warning lint
cargo clippy --all-targets -- -D warnings

# Run full test suite
cargo test

# Verify NordArch's own architecture
cargo run --bin nordarch -- check --strict

# Full 6/6 release verification (clippy, tests, check, file limits, secrets/UTF-8, speed)
.\scripts\verify-release.ps1
```

---

## License

This project is licensed under the **Functional Source License, Version 1.1, MIT Future License (`FSL-1.1-MIT`)** — see [LICENSE](LICENSE) for full terms.

- **Free for internal use:** You may use, modify, and run NordArch freely for your own personal or company work, education, and research.
- **No competing products:** You may not package, sell, or offer NordArch as a competing commercial product or service without a commercial license. For commercial licensing inquiries, please contact the copyright holder.
- **2-year MIT conversion:** Each released version automatically converts to the **MIT** License two years after its release date.
- **Trademarks:** The name **NordArch** and its logos remain the property of the copyright holder and may not be used to market competing products.

All third-party dependencies use permissive open-source licenses only (MIT, Apache-2.0, BSD, ISC, Unlicense/CC0) and are documented in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
