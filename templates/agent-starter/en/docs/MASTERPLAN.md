# MASTERPLAN — Project Blueprint

<!-- Rolling cap: keep <= 38 KB. Move 100% completed milestone specs to docs/archive/specs/. -->

## Vision (1 Sentence)
*(State what this product does, for whom, and the core outcome it guarantees.)*

## Non-Goals (Explicit "No" List)
- *(List 3–5 tempting features you refuse to build right now so scope stays tight.)*
- No premature abstractions, microservices, or plugin frameworks before a real second use case exists.
- No unapproved dependencies with restrictive licenses (GPL, LGPL, EPL).

## Locked Milestones (3:1 Cleanup Rhythm)
*(Lock 1–3 concrete pass/fail criteria before coding each milestone. Every 3 feature milestones, schedule 1 short cleanup pass with zero new features.)*

| Milestone | Goal | Locked Acceptance Criteria | Status |
| :--- | :--- | :--- | :--- |
| **M1 — Walking Skeleton** | End-to-end thin slice through `model → engine → storage → app` | 1. Core flow runs end-to-end.<br>2. `nordarch check --strict` exits `0`.<br>3. Failing test written first and now green. | Planned |
| **M2 — Core Feature** | *(Define next user-visible capability)* | 1. *(Criterion 1)*<br>2. *(Criterion 2)* | Planned |
| **M3 — Polish & Guards** | *(Edge cases, UI/CLI polish, click tests)* | 1. *(Criterion 1)*<br>2. *(Criterion 2)* | Planned |
| **C1 — 3:1 Cleanup** | **0 new features.** Remove dead code, simplify seams, roll docs if `> 35 KB` | 1. `nordarch cleanup` clean.<br>2. All tests & `check --strict` green. | Planned |

## Definition of Done (Every Milestone)
- Automated tests (including real click tests for new UI) pass with zero warnings.
- Double independent review returns **APPROVED (0 P0, 0 P1)**: Code Reviewer + Functional/Visual Reviewer (`1440×800 px` screenshots for UI).
- `docs/arch.json`, `docs/HANDOVER.md`, and `docs/DECISIONS.md` updated.
- `nordarch check --strict`, `nordarch diff --base main --strict`, and `nordarch review --base main --strict` exit `0`.
