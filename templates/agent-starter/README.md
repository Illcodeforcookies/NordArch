# NordArch Day-1 Pro Agent Starter Kit (`templates/agent-starter/`)

*Battle-tested, 100% project-agnostic rules, architecture blueprint, reviewer checklists, rolling memory templates, plug-and-play hooks, and kickoff prompts — designed to keep new projects clean from Day 1.*

*English · Svenska nedan*

---

## What's Inside

| File / Folder | Purpose |
| :--- | :--- |
| [`arch.starter.json`](arch.starter.json) | Ready-to-use `docs/arch.json` blueprint (`foundation → core → adapters → interface`, flow budget, edge-case matrix) |
| [`en/AGENTS.md`](en/AGENTS.md) · [`sv/AGENTS.md`](sv/AGENTS.md) | Compact entrypoint (fits on one screen) with Day-1 guardrails & NordArch 2.0 loop |
| [`en/rules/`](en/rules/) · [`sv/rules/`](sv/rules/) | 4 focused rule cards (Safety, Architecture, Review & 3:1 Rhythm, Engineering Principles) |
| [`en/skills/`](en/skills/) · [`sv/skills/`](sv/skills/) | 2 independent reviewer checklists (Code Review + Functional/Visual Review) |
| [`en/docs/`](en/docs/) · [`sv/docs/`](sv/docs/) | Rolling `MASTERPLAN.md` (`≤ 38 KB`), `HANDOVER.md` (`≤ 45 KB`), and `DECISIONS.md` (`≤ 45 KB`) templates |
| [`hooks/`](hooks/) | Plug-and-play `hooks.json` + git safety guard, fail-closed commit gate (PS1 + POSIX), file-size warning (`600/800`), full-file write guard |

---

## 30-Second Setup (New Project)

**English (PowerShell):**
```powershell
New-Item -ItemType Directory -Force .agents\rules, .agents\skills, .agents\hooks, docs | Out-Null
Copy-Item templates\agent-starter\arch.starter.json .\docs\arch.json
Copy-Item templates\agent-starter\en\AGENTS.md .\AGENTS.md
Copy-Item templates\agent-starter\en\rules\* .\.agents\rules\
Copy-Item templates\agent-starter\en\skills\* .\.agents\skills\
Copy-Item templates\agent-starter\en\docs\* .\docs\
Copy-Item templates\agent-starter\hooks\hooks.json .\.agents\hooks.json
Copy-Item templates\agent-starter\hooks\*.ps1, templates\agent-starter\hooks\*.sh .\.agents\hooks\
```

**Svenska (PowerShell):**
```powershell
New-Item -ItemType Directory -Force .agents\rules, .agents\skills, .agents\hooks, docs | Out-Null
Copy-Item templates\agent-starter\arch.starter.json .\docs\arch.json
Copy-Item templates\agent-starter\sv\AGENTS.md .\AGENTS.md
Copy-Item templates\agent-starter\sv\rules\* .\.agents\rules\
Copy-Item templates\agent-starter\sv\skills\* .\.agents\skills\
Copy-Item templates\agent-starter\sv\docs\* .\docs\
Copy-Item templates\agent-starter\hooks\hooks.json .\.agents\hooks.json
Copy-Item templates\agent-starter\hooks\*.ps1, templates\agent-starter\hooks\*.sh .\.agents\hooks\
```

| AI Tool | Entrypoint |
| :--- | :--- |
| **Claude Code** | Add `@AGENTS.md` to `CLAUDE.md` (or copy `AGENTS.md` there) |
| **Cursor** | Keep `AGENTS.md` in root or copy rule cards into `.cursor/rules/` |
| **Antigravity / Codex / Windsurf** | Keep `AGENTS.md` + `.agents/hooks.json` + `.agents/rules/` + `.agents/skills/` |
| **GitHub Copilot** | Copy `AGENTS.md` to `.github/copilot-instructions.md` |
| **Git / CI** | Copy `hooks/nordarch-commit-gate.sh` to `.git/hooks/pre-commit` (or call `.ps1` in CI) |

---

## Day-1 Copy-Paste Prompts

**Start a milestone:**
> Lock 1–3 concrete acceptance criteria from `docs/MASTERPLAN.md`, run `nordarch task` and `nordarch mission start`, write the failing test first, implement the smallest clean slice inside `Features/<Feature>/`, and prove it with real test output (plus `1440×800` screenshots for UI).

**Run double independent review:**
> Review this diff with zero prior chat history or excuses: (1) Code Review using `.agents/skills/code-review.md` (including the Big-Picture Debt P1 question), and (2) Functional/Visual Review using `.agents/skills/feature-review.md` (6 critical questions on real `1440×800` screenshots or CLI output).

**Run a 3:1 cleanup pass:**
> Zero new features. Run `nordarch cleanup` and `nordarch dupes`, remove dead code, duplicates, and replaced helpers, check for files nearing 600 lines, roll `HANDOVER.md` / `DECISIONS.md` into `docs/archive/` if over ~35 KB, and verify `nordarch check --strict` exits `0`.

**Debug without breaking architecture:**
> Apply the 2-Strikes Rule: after 2 failed fixes on the same assumption, stop, write down the assumption, and prove it directly before attempt #3. Use `nordarch whatif` before changing any dependency.

---

## Svenska snabbpromptar från dag 1

- **Starta etapp:** *"Lås 1–3 konkreta godkännandekrav ur `docs/MASTERPLAN.md`, kör `nordarch task` och `nordarch mission start`, skriv det röda testet först, bygg minsta rena lösning i `Features/<Funktion>/` och visa verkliga testutdata (plus `1440×800`-bilder för UI)."*
- **Dubbel oberoende granskning:** *"Granska diffen helt utan tidigare chatthistorik eller ursäkter: (1) kodgranskning enligt `.agents/skills/granska-kod.md` (inkl. storbildsfrågan om skuld), och (2) funktions-/bildgranskning enligt `.agents/skills/granska-funktion.md` (6 tvingande frågor på riktiga `1440×800`-bilder eller CLI-utdata)."*
- **3:1-städrunda:** *"0 nya funktioner. Kör `nordarch cleanup` och `nordarch dupes`, rensa död kod, dubbletter och gamla hjälpare, kolla filer nära 600 rader, rulla in `HANDOVER.md`/`DECISIONS.md` i `docs/archive/` om över ~35 KB och verifiera att `nordarch check --strict` ger exit `0`."*
- **Felsökning:** *"Följ 2-strikes-regeln: efter 2 misslyckade rättningar på samma antagande, stanna, skriv ner antagandet och bevisa det direkt innan försök nr 3. Kör `nordarch whatif` innan du ändrar ett beroende."*

---

## Why These Rules Work

| Rule / Hook | What it prevents from Day 1 |
| :--- | :--- |
| **Feature Folders (`Features/<Feature>/`)** | Prevents flat `Views/`/`ViewModels/` piles, cross-feature spaghetti, and 40+-file junk drawers |
| **Soft 600 / Hard 800 (anti-ping-pong)** | Keeps files readable without meaningless `*Ops` micro-splits bouncing logic back and forth |
| **Zero `_suppress*` / `_isUpdating*` flags** | Prevents hidden event-loop hacks; forces explicit state machines or unidirectional flow |
| **Full-file write guard (comment/string-stripped)** | Closes partial-edit loopholes and blocks secrets, empty `catch`, and suppress flags immediately |
| **Git guard + fail-closed commit gate** | Blocks force-push, `--no-verify`, direct push to `main`, secret commits, and missing/inconsistent `nordarch` checks |
| **Big-Picture Debt P1 Gate + 6 screenshot questions** | Catches added debt, parallel leftovers, broken buttons, and `1440×800` layout glitches before merge |
| **Rolling doc caps (`38/45 KB`) + `arch.starter.json`** | Keeps AI context sharp and cheap as the project grows |

> *Inheriting an existing messy repo? Start with `nordarch diff --base main --strict` so zero new issues sneak in while you clean up step by step.*
