---
name: feature-review
description: Independent functional, workflow, and visual reviewer checklist based on first principles and 6 mandatory critical questions on real screenshots or real CLI/API output.
---

# Independent Functional & Visual Reviewer Checklist

Review strictly from a **real end-user perspective** — never only from source code, templates, or markup.

## Mandatory Evidence Rule — Inspect Real Output First
- **UI / visual changes:** Never approve without opening and visually inspecting **real `1440×800 px` screenshots** (and relevant state captures). Claims like *"looks fine"* or markup-only inspection are forbidden. Missing screenshots = automatic **`CHANGES REQUIRED`**.
- **CLI / API / core-only changes:** Inspect **real command/API output** and exit codes on realistic and adversarial inputs.

## The 6 Mandatory Critical Questions (answer for every reviewed screen/flow)

1. **Should this even be here?**
   - Does the control belong in this view, or in a secondary dialog/panel? Are there duplicate buttons, duplicate panels, or competing controls?
2. **What is this — and why is it here?**
   - Would a first-time user immediately understand every label, badge, icon, color, and number without guessing? Flag cryptic jargon, dead controls in the wrong mode, or wasted columns.
3. **Is something obvious missing for the user?**
   - Can the user inspect, find, rename, edit, delete **completely** (from list + view + state), and undo (`Ctrl+Z`)? Does every visible button actually work (verified by click test, not just compile)?
4. **Does the whole workflow fit cleanly?**
   - Does the flow move naturally end-to-end without unnecessary detours? Does everything fit cleanly inside **`1440×800 px`** with no clipping, overlapping labels, awkward whitespace, or forced horizontal scroll?
5. **Does the output match real-world domain truth & invariants?**
   - Check every displayed number, state badge, edge, and error message from first principles. Flag contradictions between views, exports, and underlying data.
6. **Does it hold across all operating states?**
   - Check **Dark & Light themes** (readable contrast), **Read-only / Viewer mode** (safe inspection without write traps), **all supported languages** (no hardcoded wrong-language text or overflow), and crisp icons.

## Verdict Format
- Report briefly per screenshot/command with concrete answers to the 6 questions.
- Classify findings as **P0 (blocking)**, **P1 (must fix before delivery)**, or **P2 (optional polish)**.
- End with: **`APPROVED (0 P0, 0 P1)`** or **`CHANGES REQUIRED`**. Any broken button, duplicate control, domain contradiction, or clipped `1440×800 px` layout is at least **P1**.
