# 03 — Subagents, Testing & Independent Review

## Coordination & 3:1 Rhythm
- **Lead architect:** Breaks work down from `docs/MASTERPLAN.md` and keeps `docs/arch.json`, `docs/HANDOVER.md`, and `docs/DECISIONS.md` current after major deliveries.
- **3:1 rhythm:** After every 3 major feature deliveries, run **1 short cleanup/simplification pass** with zero new features.
- **Parallel isolation:** Use isolated branches or Git worktrees when running parallel tracks or while the product owner runs the app locally. Run double independent review and fixes **in parallel per track**; merge to `main`, update shared docs, and run final release verification **sequentially** (one track at a time).
- **Flag high-risk steps:** Call out architecturally heavy, core-critical, or high-risk steps before coding so the right review depth and model tier can be chosen.

## Test-First, Fast Re-runs & UI Guardrails
- **Locked acceptance contract:** Lock 1–3 concrete pass/fail criteria *before* writing code so goalposts never shift afterwards.
- **Test first:** Write a failing test before implementing a feature or bugfix. Never delete or weaken tests or benchmarks just to get green.
- **Targeted re-runs vs full release receipt:** During active debugging, run targeted test filters or a `-OnlyFailed` rerun for fast feedback. Whenever code changed or an earlier run stopped mid-way, always finish with a **full** end-to-end verification run before issuing a release receipt.
- **Click-through UI protection:** Every new button, menu, panel, or dialog needs a real automated click test (not just compilation) plus layout verification at **`1440×800 px`**. Never use unhandled fire-and-forget async handlers (`async void`).

## Double Independent Review & Release Gate
- **Anti-leakage rule:** Never pass the implementer's chat history, reasoning, or excuses to an independent reviewer — pass only the locked acceptance criteria, the diff, and real command outputs or screenshots.
- **Two independent reviews per milestone:**
  1. **Code reviewer** (`.agents/skills/code-review.md`): architecture, determinism, first principles, licenses, duplication, and the mandatory Big-Picture Debt P1 question.
  2. **Functional/visual reviewer** (`.agents/skills/feature-review.md`): inspects real `1440×800 px` screenshots (or real CLI/API output for non-UI tasks) using the 6 mandatory critical questions across themes, read-only mode, and languages.
- **Final gate before commit:** Fix all P0/P1 findings and re-review until both reviewers return **APPROVED**. Verify `nordarch check --strict`, `nordarch diff --base main --strict`, and `nordarch review --base main --strict` (exit `0`), run full verification, then commit. Run an extra full audit before major releases, large merges, or 3:1 cleanup passes.

## Rolling Documentation Roles & Size Caps
- **`docs/HANDOVER.md` (cap `≤ 45 KB`):** Short current state, active branch, open P2s, and next step (max 2–3 lines per delivery).
- **`docs/DECISIONS.md` (cap `≤ 45 KB`):** Architecture/design decisions and *why* (no raw log filenames or memory dumps).
- **`docs/MASTERPLAN.md` (cap `≤ 38 KB`):** Roadmap and active milestone plan.
- Once `HANDOVER.md` or `DECISIONS.md` passes ~35 KB (or during a 3:1 cleanup), roll older entries into `docs/archive/`. Move 100% completed milestone specs to `docs/archive/specs/`.
