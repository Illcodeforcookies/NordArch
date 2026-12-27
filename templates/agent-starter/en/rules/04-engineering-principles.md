# 04 — Engineering Principles (First Principles & Quality Gates)

1. **Think from first principles:** Derive solutions from actual requirements, invariants, and desired outcomes instead of patching around a broken idea. After 2 failed attempts on the same approach, question the approach itself.
2. **2-Strikes Rule (attack the assumption):** After 2 failed fixes on the same assumption or test, stop, write down the assumption explicitly, and prove it directly before attempt #3.
3. **Adversarial edge cases & core invariants:** Always test empty inputs, extreme values, degenerate geometry/data, special characters, Unicode, double-clicks, and missing fields. Enforce core invariants in code — never swallow failures silently.
4. **Test what the user actually sees & explain every number:** Verify real outputs, totals, screenshots, and error messages — never accept *"looks reasonable."* Every displayed number or delta must be traceable and explainable.
5. **Test or hook beats prose rule:** Whenever the same review comment shows up twice, convert it into an automated test or enforcement hook so it cannot regress silently.
6. **Delete before adding & clean up safely:** Keep interfaces and code minimal. Remove dead code, superseded views, and obsolete fallbacks in the same delivery (after checking all callers and keeping tests green).
7. **Build the lever & idempotency:** Automate recurring checks via scripts or tests. Re-running an import, build, scan, or calculation must always produce the exact same end state.
8. **Shorten distance & dare to tear down:** Reduce both **user distance** (fewer clicks, dialogs, and context switches) and **code distance** (fewer layers and thin wrappers). When a patched design grows bloated, tear it down and rebuild it straight from first principles.
