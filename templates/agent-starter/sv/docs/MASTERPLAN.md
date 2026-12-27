# MASTERPLAN — Projektplan

<!-- Rullande tak: håll <= 38 KB. Flytta 100 % avslutade etappplaner till docs/archive/specs/. -->

## Vision (1 mening)
*(Beskriv vad produkten gör, för vem och vilket huvudresultat den alltid garanterar.)*

## Nej-lista (det vi medvetet väljer bort)
- *(Lista 3–5 lockande saker vi inte bygger just nu så att omfånget hålls vasst.)*
- Inga för tidiga abstraktioner, mikrotjänster eller plugin-ramverk innan det finns ett verkligt andra användningsfall.
- Inga beroenden med otillåtna licenser (GPL, LGPL, EPL).

## Låsta etapper (3:1-städrytm)
*(Lås 1–3 konkreta godkännandekrav innan varje etapp kodas. Efter var 3:e funktionsetapp körs 1 kort städrunda utan nya funktioner.)*

| Etapp | Mål | Låsta godkännandekrav | Status |
| :--- | :--- | :--- | :--- |
| **E1 — Första tunna spåret** | Hel körning genom `model → engine → storage → app` | 1. Huvudflödet kör från start till mål.<br>2. `nordarch check --strict` ger exit `0`.<br>3. Rött test skrivet först och nu grönt. | Planerad |
| **E2 — Kärnfunktion** | *(Definiera nästa användarsynliga funktion)* | 1. *(Krav 1)*<br>2. *(Krav 2)* | Planerad |
| **E3 — Puts & spärrar** | *(Kantfall, UI-/CLI-puts och klicktester)* | 1. *(Krav 1)*<br>2. *(Krav 2)* | Planerad |
| **S1 — 3:1-städrunda** | **0 nya funktioner.** Rensa död kod, förenkla fogar, rulla dokument om `> 35 KB` | 1. `nordarch cleanup` ren.<br>2. Alla tester & `check --strict` gröna. | Planerad |

## Klar-definition (varje etapp)
- Automatiska tester (inkl. riktiga klicktester för nytt UI) passerar med 0 varningar.
- Dubbel oberoende granskning ger **GODKÄND (0 P0, 0 P1)**: kodgranskare + funktions-/bildgranskare (`1440×800 px`-skärmdumpar för UI).
- `docs/arch.json`, `docs/HANDOVER.md` och `docs/DECISIONS.md` uppdaterade.
- `nordarch check --strict`, `nordarch diff --base main --strict` och `nordarch review --base main --strict` ger exit `0`.
