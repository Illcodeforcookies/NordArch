# NordArch

*Read this in [Svenska](README.sv.md).*

**A local, deterministic architecture tool that provides a clear one-page visual map for humans and fast, exact answers for AI agents — powered by a single source of truth.**

![NordArch City Plan overview](docs/assets/screenshot-map.png)

NordArch scans your codebase locally and compares reality against a simple, machine-readable architecture file (`docs/arch.json`). The result is presented both in a clean, build-free desktop UI for humans and through a blazing-fast command-line interface (CLI) for AI agents and CI.

---

## Why NordArch?

- **Single source of truth (`docs/arch.json`):** Zones, allowed dependencies, boundary rules, flow budgets, building blocks, and edge cases are defined in one place.
- **Two interfaces, one truth:**
  - **Human UI (`nordarch-app` / `nordarch ui`):** A 10-second one-page overview without hairball graphs, built in pure HTML5 Canvas with zero Node.js and zero Electron.
  - **Agent CLI (`nordarch`):** Deterministic, token-efficient answers in milliseconds (~7 ms) so AI agents find the right building blocks and respect your architecture rules.
- **100% local and read-only by default:** Preview any code folder with one click without creating or modifying a single file in the target project.

---

## Key Features

- **4 interactive lenses:** Switch seamlessly between **Map**, **Flows**, **Edge Cases**, and **Building Blocks**.
- **Multi-language support:** Exact pure-Rust AST analysis for **Rust**, **TypeScript/JavaScript**, **Python**, **C#** (`.sln`, `.csproj`, Avalonia `.axaml`), and **SQL (SQLite/PostgreSQL)**.
- **Folder explorer & 1-click preview:** Browse local repositories and open any code folder in read-only preview mode — even without an existing `docs/arch.json`.
- **Delivery & contract guard (`review`):** Compare your working tree against a Git baseline with a traffic-light verdict, contract diff, new findings, new dependencies, test coverage, and 1-click AI rework prompt.
- **Risk radar (`hotspots`):** Deterministically rank where the next hour helps most by combining change heat, blast radius, block size, test gaps, and findings.
- **Clickable edges (`why`) & Cleanup (`cleanup`):** Click any dependency arrow to inspect the exact files and symbols behind it, or review possibly unused files, public symbols, and deprecated blocks in one place.
- **Change heat & hidden Git couplings (`heat`):** Highlight the most frequently changed blocks (30/90 days) and surface blocks that change together in Git without a direct code dependency.
- **Exclude third-party or generated code:** Skip vendored or generated folders via `meta.exclude_paths`, `nordarch exclude add|remove`, or 1-click **Exclude folder** in the UI — without losing automatic drift detection for the rest of your codebase.
- **Morning Inbox & themes:** Review AI proposals (new blocks, learnings, exclusions) with one click, pick from 7 built-in color themes (*Obsidian Charcoal*, *Nordic Paper*, *High Contrast*, *Colorblind-safe*, and more), and export **PNG** / **SVG** maps.

---

## Visual Preview

| Change heat & hidden Git couplings | Risk radar (Hotspots) |
| :---: | :---: |
| ![NordArch Change Heat and hidden Git couplings](docs/assets/screenshot-heat.png) | ![NordArch Risk Radar panel](docs/assets/screenshot-hotspots.png) |
| Highlights frequently changed blocks and blocks that co-change in Git without a direct code edge. | Ranks active blocks by heat, blast radius, size, test gaps, and architecture findings. |

---

## Getting Started

### Option 1 — Windows Installer or Portable ZIP (no Rust required)
Download the latest release (`1.0.0`) from **GitHub Releases**:
- **`NordArch-Setup-1.0.0-x64.exe`** — Standard installer (Swedish/English, custom folder, Start Menu shortcut, optional `PATH`, clean uninstall).
- **`NordArch-1.0.0-win-x64-portable.zip`** — Standalone portable bundle with `install-portable.ps1` and `uninstall-portable.ps1`.
- **`SHA256SUMS.txt`** — Checksums for verifying the downloads.

### Option 2 — Build from source
Requires [Rust](https://www.rust-lang.org/) (no C compilers, no Node.js):

```powershell
cargo install --path .
```

This installs two binaries:
- **`nordarch`** — Command-line tool (Agent CLI) and local web server.
- **`nordarch-app`** — Terminal-free window launcher for Windows.

### Launch the UI
- **Without a terminal:** Double-click `nordarch-app.exe` (or run `scripts/install.ps1 -CreateShortcut` once to create a Windows Start Menu shortcut).
- **From a terminal:** Run `nordarch ui` in any project directory (opens in read-only preview mode if `docs/arch.json` does not exist yet).

---

## AI Agent Workflow (Hooks & Handover)

Give AI agents accurate context in milliseconds while keeping them inside your architecture boundaries:

1. **1-command setup:** Run `nordarch setup --write` in your repository to generate `docs/arch.json`, an `AGENTS.md` rule block, and a stop hook.
2. **Quality hook / CI gate:** Enforce architecture and contract checks automatically before commits or deliveries:
   ```powershell
   nordarch check --strict
   nordarch review --base main --strict
   ```
3. **Short AI memory (Handover + Learnings):** Keep a concise 10-second `docs/HANDOVER.md` for session state, and let agents propose block-specific rules via the Morning Inbox (`nordarch proposal add learning <block> --rule "..."`) — stored as plain Markdown in `docs/learnings/` and automatically included in `nordarch brief <block>`.

See [docs/AGENT_SETUP.md](docs/AGENT_SETUP.md) for copy-paste `AGENTS.md` templates, hook snippets (PowerShell & POSIX/Git), and handover conventions in both English and Swedish.

---

## Common CLI Commands

```powershell
nordarch check --strict      # Validate rules, zones, and forbidden dependencies
nordarch overview            # High-level overview of zones and building blocks
nordarch brief <block|file>  # One-call compact briefing tailored for AI agents
nordarch focus <block>       # Details and dependencies for a specific block
nordarch impact <block>      # Show what is affected when changing a block
nordarch path <from> <to>    # Show the dependency path between two blocks
nordarch why <from> <to>     # Explain exact files and symbols behind an edge
nordarch review --base main  # Delivery & contract diff against a Git baseline
nordarch hotspots            # Risk radar ranking where the next hour helps most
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
