---
name: code-review
description: Independent code review checklist against docs/arch.json, first principles, determinism, memory, culture, file size, duplication, debt, and safety rules.
---

# Independent Code Reviewer Checklist

Review every changed file strictly against the items below and end with a clear verdict: **`APPROVED (0 P0, 0 P1)`** or **`CHANGES REQUIRED`**.

> **Anti-leakage:** Judge only from the locked acceptance criteria, the diff, and real test/CLI outputs — never rely on the implementer's reasoning or excuses.

1. **Architecture lock (`docs/arch.json`):** No forbidden dependencies, no cycles, and no cross-imports between sibling `Features/<Feature>/` folders. Check `nordarch check --strict` and `nordarch diff --base main --strict` (exit `0`).
2. **First principles & core invariants:** Root cause fixed without symptom patching? Are core invariants enforced cleanly rather than swallowed silently?
3. **Concurrency, determinism & targeted state checks:** No mutable global/static state, no unsorted parallel outputs, no shared temp files. Identical output on 1 vs N threads. On core/state changes, run targeted `nordarch state <block>` (use `--kind flags` only when hunting flag clutter — not repo-wide by default).
4. **Adversarial edge cases & explained numbers:** Are empty, extreme, Unicode, double-click, and degenerate cases tested alongside user-visible totals?
5. **Dual culture & serialization:** User display locale kept strictly separate from `InvariantCulture` / ISO formats in files, JSON, APIs, and logs; tests pass under both default locale and invariant globalization.
6. **Memory, file size & code hygiene:** Avoid unnecessary allocations; files respect **soft 600 / hard 800 lines** without artificial ping-pong `*Ops` splits; **0** new re-entrancy suppress flags (`_suppress*`, `_isUpdating*`, `_isSyncing*`, `_skip*`, `_ignore*`); **0** unhandled fire-and-forget `async void`; **0** empty `catch` blocks; no prose rules pasted as code comments.
7. **Security, privacy & licenses:** Zero secrets, credentials, real customer data, or private paths. Any new third-party package uses a permissive license (MIT/BSD/Apache-2.0/Boost/ISC) and is listed in `THIRD_PARTY_NOTICES.md`.
8. **Single truth & zero duplication:** Check every new/changed helper against `docs/arch.json` (`nordarch find`). Reject (**P0/P1**) duplicated shared building blocks, new `partial`-splits on growing god classes, or newly added shared blocks missing from `docs/arch.json`.
9. **Deletion of replaced code & stale tests (P0/P1):** When replacing a view, dialog, or engine, the old code and obsolete tests **must** be deleted or updated in the same delivery. Return **CHANGES REQUIRED** if abandoned code lingers only because old tests call it.
10. **Big-Picture Debt & Backdoor Question (Mandatory P1 Gate):** Always answer explicitly:
    > *"Has this delivery increased technical debt, used a backdoor around an architecture rule, or built parallel functionality without deleting the old one?"*
    **If "Yes" → automatic `CHANGES REQUIRED (P1)`.**
11. **Verification evidence:** Confirm full test suite, linter (0 warnings), `nordarch check --strict`, and `nordarch review --base main --strict` ran green on the final diff.
