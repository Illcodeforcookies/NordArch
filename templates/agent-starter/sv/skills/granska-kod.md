---
name: granska-kod
description: Oberoende kodgranskning mot docs/arch.json, first principles, determinism, minne, kultur, filstorlek, dubbelkod, teknisk skuld och säkerhetsregler.
---

# Checklista för oberoende kodgranskare

Granska alla ändrade filer strikt mot punkterna nedan och avsluta med tydlig dom: **`GODKÄND (0 P0, 0 P1)`** eller **`ÄNDRA FÖRST`**.

> **Anti-läckage:** Bedöm enbart utifrån låsta godkännandekrav, diff och verkliga test-/CLI-utdata — aldrig byggarens resonemang eller bortförklaringar.

1. **Arkitekturlås (`docs/arch.json`):** Inga otillåtna beroenden, inga cirklar och inga korsberoenden mellan syskonmappar i `Features/<Funktion>/`. Kontrollera `nordarch check --strict` och `nordarch diff --base main --strict` (exit `0`).
2. **First principles & grundinvarianter:** Är grundorsaken löst utan symptom-lappning? Kontrolleras grundinvarianter utan att sväljas tyst?
3. **Trådsäkerhet, determinism & riktad tillståndskoll:** Inga muterbara globala/statiska fält, inga osorterade parallella resultat, inga delade tempfiler. Samma utfall på 1 och N trådar. Vid ändring i kärn- eller tillståndslogik: kör riktad `nordarch state <kloss>` (`--kind flags` bara vid felsökning av flagg-kluster — inte brett över hela repot).
4. **Elaka testfall & förklarade tal:** Finns elaka kantfall (tomma, extrema, Unicode/åäö, dubbelklick) och tester på användarsynliga summor/värden?
5. **Två kulturer & format:** Användarvisning tydligt skild från `InvariantCulture`/ISO i filer, JSON, API och loggar; testerna passerar i både standardkultur och invariant globalisering.
6. **Minne, filstorlek & kodhygien:** Undvik onödiga allokeringar; följ **mjuk varning 600 / hård gräns 800 rader** utan konstgjorda ping-pong `*Ops`-uppdelningar; **0** nya suppress-flaggor (`_suppress*`, `_isUpdating*`, `_isSyncing*`, `_skip*`, `_ignore*`); **0** ohanterade `async void`; **0** tomma `catch`-block; inga regeltexter som kodkommentarer.
7. **Säkerhet, integritet & licenser:** Inga hemligheter, nycklar, riktiga kunddata eller privata sökvägar. Nya tredjepartsberoenden använder enbart tillåtna öppna licenser (MIT/BSD/Apache-2.0/Boost/ISC) och står i `THIRD_PARTY_NOTICES.md`.
8. **En sanning & noll dubbelkod:** Kontrollera nya/ändrade hjälpfunktioner mot `docs/arch.json` (`nordarch find`). Ge **ÄNDRA FÖRST (P0/P1)** om leveransen dubbelkodar en befintlig byggkloss, lägger till nya `partial`-uppdelningar på jätteklasser eller missar att lägga in en ny delad kloss i `docs/arch.json`.
9. **Borttagning av ersatt kod & gamla tester (P0/P1):** När en vy, dialog eller motor ersätts måste gammal kod och gamla tester tas bort eller uppdateras i samma leverans. Ge **ÄNDRA FÖRST** om övergiven kod ligger kvar bara för att gamla tester anropar den.
10. **Storbildsfråga — Skuld, bakvägar & parallell funktionalitet (obligatorisk P1-spärr):** Besvara alltid uttryckligen:
    > *"Har leveransen ökat teknisk skuld, använt en bakväg runt en arkitekturregel eller byggt parallell funktionalitet utan att ta bort den gamla?"*
    **Svaret "Ja" ger automatiskt `ÄNDRA FÖRST (P1)`.**
11. **Verifieringsbevis:** Bekräfta att alla tester, lint (0 varningar), `nordarch check --strict` och `nordarch review --base main --strict` körts grönt på slutlig diff.
