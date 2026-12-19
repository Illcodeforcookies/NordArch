# NordArch

*Read this in [Svenska](README.sv.md).*

**A local, deterministic architecture tool that provides a clear one-page visual map for humans and fast, exact answers for AI agents — powered by a single source of truth.**

NordArch scans your codebase locally and compares reality against a simple, machine-readable architecture file (`docs/arch.json`). The result is presented both in a clean, build-free desktop UI for humans and through a blazing-fast command-line interface (CLI) for AI agents and CI.

---

## Why NordArch?

- **Single source of truth (`docs/arch.json`):** Zones, allowed dependencies, boundary rules, flow budgets, building blocks, and edge cases are defined in one place.
- **Two interfaces, one truth:**
  - **Human UI (`nordarch-app` / `nordarch ui`):** A 10-second one-page overview without hairball graphs, built in pure HTML5 Canvas with zero Node.js and zero Electron.
  - **Agent CLI (`nordarch`):** Deterministic, token-efficient answers in milliseconds so AI agents find the right building blocks and respect your architecture rules.
- **100% local and read-only by default:** Preview any code folder with one click without creating or modifying a single file in the target project.

---

## Key Features

- **4 interactive lenses:** Switch seamlessly between **Map**, **Flows**, **Edge Cases**, and **Building Blocks**.
- **Multi-language support:** Exact pure-Rust AST analysis for **Rust**, **TypeScript/JavaScript**, **Python**, **C#**, and **SQL (SQLite/PostgreSQL)**.
- **Folder explorer & 1-click preview:** Browse local repositories and open any code folder in read-only preview mode — even without an existing `docs/arch.json`.
- **Clickable edges (`why`) & Cleanup (`cleanup`):** Click any dependency arrow to inspect the exact files and symbols behind it, or review possibly unused files, public symbols, and deprecated blocks in one place.
- **Change heat & hidden Git couplings (`heat`):** Highlight the most frequently changed blocks (30/90 days) and surface blocks that change together in Git without a direct code dependency.
- **Exclude third-party or generated code:** Skip vendored or generated folders via `meta.exclude_paths`, `nordarch exclude add|remove`, or 1-click **Exclude folder** in the UI — without losing automatic drift detection for the rest of your codebase.
- **Git history & health trend:** Compare your architecture against previous commits (`diff`), view changes as a ghost overlay on the map, and track architecture health over time (`trend`).
- **Morning Inbox:** Parallel AI agents can submit proposals to `.nordarch/proposals/` for you to review and approve with a single click in the UI.
- **Themes & export:** 7 built-in color themes (including *Obsidian Charcoal*, *Nordic Paper*, *High Contrast*, and *Colorblind-safe*) plus 1-click **PNG** and **SVG** export.

---

## Getting Started

### 1. Build and install from source
Requires [Rust](https://www.rust-lang.org/) (no C compilers, no Node.js).

```powershell
cargo install --path .
```

This installs two binaries:
- **`nordarch`** — Command-line tool (Agent CLI) and local web server.
- **`nordarch-app`** — Terminal-free window launcher for Windows.

### 2. Open the UI
- **Without a terminal:** Double-click `nordarch-app.exe` (or run `scripts/install.ps1 -CreateShortcut` once to create a Windows Start Menu shortcut).
- **From a terminal:** Run in any project directory:
  ```powershell
  nordarch ui
  ```
  If the project does not have a `docs/arch.json`, it automatically opens in read-only preview mode.

### 3. Save an architecture map in a project
To generate a starter map (`docs/arch.json`) and save it in your project:

```powershell
nordarch setup --write
```

---

## Common CLI Commands

```powershell
nordarch check --strict      # Validate rules, zones, and forbidden dependencies
nordarch overview            # High-level overview of zones and building blocks
nordarch brief               # Compact summary tailored for AI agents
nordarch focus <block>       # Details and dependencies for a specific block
nordarch impact <block>      # Show what is affected when changing a block
nordarch path <from> <to>    # Show the dependency path between two blocks
nordarch why <from> <to>     # Explain exact files and symbols behind an edge
nordarch cleanup             # List possibly unused files/symbols and deprecated blocks
nordarch heat                # Show change heat & hidden Git couplings (30/90 days)
nordarch exclude add <glob>  # Exclude a third-party or generated path in arch.json
nordarch diff                # Compare current architecture against Git baseline
nordarch trend               # Show architecture health trend over time
```

### Excluding Third-Party or Generated Code

To ignore imported third-party libraries or generated folders (preventing false line-limit, cycle, drift, cleanup, and heat noise while keeping drift detection active for all other folders), add `exclude_paths` under `meta` in `docs/arch.json`:

```json
{
  "meta": {
    "roots": ["src"],
    "exclude_paths": ["src/ThirdParty/**", "vendor/**"]
  }
}
```

> **Note:** `exclude_paths` is primarily intended for imported third-party libraries or generated code. Developers and AI agents must **never** use it to hide cycles, line-limit violations, or other architecture issues in your own code.

You can also manage exclusions directly from the UI (**Excluded paths** in Overview, or 1-click **Exclude folder** / **Exclude file** in the Inbox) or with `nordarch exclude add|remove <glob>`.

---

## File Structure & Ownership

NordArch intentionally separates intent, layout, and generated cache into four distinct files:

| File | Tracked in Git? | Purpose |
| :--- | :--- | :--- |
| `docs/arch.json` | Yes | Single source of truth for zones, rules, building blocks, flows, and edge cases. |
| `docs/arch.layout.json` | Optional | District positions, collapsed groups, and selected theme. Safe to delete without data loss. |
| `.nordarch/observed.json` | No (gitignored) | Fast code-scanner cache (automatically rebuilt in milliseconds). |
| `.nordarch/proposals/*.json` | No (gitignored) | Proposals from AI agents, reviewed and approved in the UI Morning Inbox. |

More technical documentation is available in [docs/ARKITEKTUR.md](docs/ARKITEKTUR.md) *(Swedish)*.

---

## Development & Verification

```powershell
# Check code quality with zero warnings
cargo clippy --all-targets -- -D warnings

# Run all tests
cargo test

# Verify NordArch's own architecture
cargo run -- check --strict
```

---

## License

This project is licensed under the **Functional Source License, Version 1.1, MIT Future License (`FSL-1.1-MIT`)** — see [LICENSE](LICENSE) for full terms.

- **Free for internal use:** You may use, modify, and run NordArch freely for your own personal or company work, education, and research.
- **No competing products:** You may not package, sell, or offer NordArch as a competing commercial product or service without a commercial license. For commercial licensing inquiries, please contact the copyright holder.
- **2-year MIT conversion:** Each released version automatically converts to the **MIT** License two years after its release date.
- **Trademarks:** The name **NordArch** and its logos remain the property of the copyright holder and may not be used to market competing products.

All third-party dependencies use permissive open-source licenses only (MIT, Apache-2.0, BSD, ISC, Unlicense/CC0) and are documented in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
