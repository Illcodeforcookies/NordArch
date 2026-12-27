# 03 — Underagenter, testning & oberoende granskning

## Samordning & 3:1-rytm
- **Huvudarkitekt:** Bryter ner arbetet enligt `docs/MASTERPLAN.md` och håller `docs/arch.json`, `docs/HANDOVER.md` och `docs/DECISIONS.md` aktuella efter varje större leverans.
- **3:1-rytm:** Efter var 3:e större funktionsleverans körs **1 kort städ- och förenklingsrunda** utan nya funktioner.
- **Isolering vid parallellt arbete:** Använd isolerade grenar eller Git worktrees för parallella spår och när produktägaren samtidigt kör programmet lokalt. Kör dubbel oberoende granskning och rättning **parallellt per spår**; sammanslagning till `main`, gemensam dokumentation och slutlig release-verifiering görs **sekventiellt** (ett spår i taget).
- **Flagga tunga steg i förväg:** Flagga tydligt före kodning på arkitekturtunga, kärnkritiska eller högrisksteg så rätt granskningsdjup och modellnivå kan väljas.

## Test först, smart återkörning & UI-skydd
- **Låst godkännandekontrakt:** Lås 1–3 konkreta godkännandekrav *innan* kod skrivs så målstolparna inte flyttas i efterhand.
- **Test först:** Skriv ett rött test före ny funktionalitet eller buggrättning. Ta aldrig bort eller försvaga tester eller mätband för att få grönt.
- **Riktad återkörning mot fullt release-kvitto:** Under aktiv felsökning körs riktade testfilter eller `-OnlyFailed`-återkörning för snabba svar. När kod ändrats eller en körning avbröts mitt i krävs alltid en **hel** slutverifiering för release-kvittot.
- **Klicktestat UI-skydd:** Varje ny knapp, meny, panel eller dialog ska täckas av ett riktigt automatiskt klicktest (inte bara kompilering) samt verifieras mot **`1440×800 px`**. Använd aldrig ohanterade `async void`-anrop.

## Dubbel oberoende granskning & slutgrind
- **Anti-läckage:** Skicka aldrig byggarens chatthistorik, resonemang eller bortförklaringar till en oberoende granskare — skicka enbart låsta krav, diff och verkliga körutdata eller skärmdumpar.
- **Två oberoende granskningar per etapp:**
  1. **Kodgranskare** (`.agents/skills/granska-kod.md`): arkitektur, determinism, first principles, licenser, dubbelkod och den obligatoriska storbildsfrågan om teknisk skuld.
  2. **Funktions- & bildgranskare** (`.agents/skills/granska-funktion.md`): synar riktiga `1440×800 px`-skärmdumpar (eller riktiga CLI-/API-utdata när UI saknas) utifrån de 6 tvingande frågorna i mörkt/ljust tema, skrivskyddat läge och alla språk.
- **Slutgrind före commit:** Åtgärda alla P0-/P1-fynd och återgranska tills båda ger **GODKÄND**. Verifiera `nordarch check --strict`, `nordarch diff --base main --strict` och `nordarch review --base main --strict` (exit `0`), kör full verifiering och avsluta med egen commit. Inför skarp release, större sammanslagning eller 3:1-städrunda körs en fullständig extra revision.

## Rullande dokumentarkiv & storlekstak
- **`docs/HANDOVER.md` (tak `≤ 45 KB`):** Kort nuläge, aktiv gren, öppna P2-punkter och nästa steg (max 2–3 rader per leverans).
- **`docs/DECISIONS.md` (tak `≤ 45 KB`):** Arkitektur- och designbeslut samt *varför* (utan råa loggfilsnamn eller minnesdumpar).
- **`docs/MASTERPLAN.md` (tak `≤ 38 KB`):** Vägkarta och aktiv etappplan.
- När `HANDOVER.md` eller `DECISIONS.md` passerar ~35 KB (eller vid 3:1-städrunda) rullas äldre poster in i `docs/archive/`. Flytta 100 % avslutade etappplaner till `docs/archive/specs/`.
