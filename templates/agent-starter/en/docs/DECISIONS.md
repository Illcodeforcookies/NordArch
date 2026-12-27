# DECISIONS — Architecture & Design Log

<!-- Rolling cap: keep <= 45 KB. Record *what* was decided and *why* (no raw log filenames or memory dumps). Roll older entries into docs/archive/ once past ~35 KB. -->

## D1 — Single Source of Truth (`docs/arch.json`)
- **Date:** YYYY-MM-DD
- **Decision:** Keep zones, allowed dependencies, building blocks, flows, and edge cases in `docs/arch.json`, verified by `nordarch check --strict` and `nordarch review --base main --strict`.
- **Why:** Prevents drift between diagrams, code, and AI agent context while keeping checks fast and deterministic.
