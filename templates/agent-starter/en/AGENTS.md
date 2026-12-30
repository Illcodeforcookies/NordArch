# AGENTS.md — Project Rules

## Role & Communication
- Respond concisely in plain language without unnecessary code jargon. The product owner may not code directly.
- The lead agent coordinates focused implementation tracks and double independent review (code + functional/visual).
- Detailed rules live in `.agents/rules/` (`01-project-and-safety.md`, `02-architecture-and-quality.md`, `03-review-and-rhythm.md`, `04-engineering-principles.md`).
- System map & status: `docs/arch.json`, `docs/MASTERPLAN.md`, `docs/HANDOVER.md`, and `docs/DECISIONS.md`.

## Project Structure & Day-1 Guardrails
Keep every module clean from day one (enforced by architecture tests + `.agents/hooks/write-safety-guard.ps1`):
- **Feature Folders (`Features/<Feature>/`)** instead of flat `Views/` / `ViewModels/` piles — **0** cross-imports between sibling feature folders, hard cap **40 files/folder** (soft ~20–25), and max **40 public members** per ViewModel/Controller.
- **0** dependency cycles, **0** empty `catch` / `except: pass` blocks, **0** unhandled fire-and-forget `async void` handlers.
- **0** re-entrancy/suppress flags (`_suppress*`, `_isUpdating*`, `_isSyncing*`, `_skip*`, `_ignore*`) — use explicit state machines or unidirectional flow.

## Environment Portability
- Never hardcode machine-specific absolute paths in scripts, hooks, or tests. Derive the repository root dynamically (`$PSScriptRoot` / relative paths) so local machines and CI/cloud runners behave identically.
- Keep build caches inside your configured workspace/cache location and keep working trees clean of generated junk.

## Architecture & Low-Token Navigation (NordArch)
- Before reading multiple source files or adding dependencies, query `nordarch` first:
  - Start a task (blocks, contracts, docs, tests): `nordarch task "<query>" [--limit N]`
  - Compact architecture map: `nordarch overview`
  - One-call block briefing: `nordarch brief <block|file>`
  - Find block, symbol, or doc: `nordarch find <query>`
  - Block details / public signatures / callers: `nordarch focus <block>` | `nordarch api <block|file>` | `nordarch refs <symbol>`
  - Check blast radius, edge legality & exact symbols: `nordarch impact <block>` | `nordarch path <A> <B>` | `nordarch why <A> <B>`
  - Active mission lock (scope guard): `nordarch mission start|show|check|clear`
  - Simulate before editing (zero disk writes): `nordarch whatif move <block> <zone>` | `nordarch whatif edge <A> <B>`
  - Action plan & split suggestions: `nordarch plan [--limit N]` | `nordarch split <block> [--groups N]`
  - Targeted diagnostics: `nordarch dataflow` | `nordarch state [block]` *(use `--kind flags` only when hunting flag clutter, not as a constant gate)*
  - Cleanup, heat & risk radar: `nordarch cleanup` | `nordarch heat [--days 30|90]` | `nordarch hotspots [--days 30|90]`
  - Duplicate check (local, Layer 1): `nordarch dupes [--file <file>] [--base main]` *(exceptions: `nordarch dupes allow|restore <key>`)*
  - Flows, edge cases, Git diff & review: `nordarch flow [id]` | `nordarch matrix --gaps` | `nordarch diff --base main --strict` | `nordarch review --base main --strict`
  - Propose learnings without mutating `docs/arch.json`: `nordarch proposal add learning <block> --rule "..."`
  - `meta.exclude_paths` (`nordarch exclude`) is strictly for third-party/generated code — never hide issues in your own code.
- Always read the actual source files you modify before editing — contracts and summaries never replace source code.
- Before committing or delivering: `nordarch check --strict`, `nordarch diff --base main --strict`, and `nordarch review --base main --strict` must pass (exit `0`).
