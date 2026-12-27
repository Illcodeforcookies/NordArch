# DECISIONS — Arkitektur- & designbeslut

<!-- Rullande tak: håll <= 45 KB. Dokumentera *vad* som beslutades och *varför* (inga råa loggfilsnamn eller minnesdumpar). Rulla in äldre poster i docs/archive/ vid ~35 KB. -->

## D1 — En enda sanning (`docs/arch.json`)
- **Datum:** ÅÅÅÅ-MM-DD
- **Beslut:** Lagra zoner, tillåtna beroenden, byggklossar, flöden och kantfall i `docs/arch.json`, verifierat av `nordarch check --strict` och `nordarch review --base main --strict`.
- **Varför:** Hindrar att diagram, kod och AI-kontext glider isär och håller alla kontroller snabba och deterministiska.
