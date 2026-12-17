# Underagenter & Oberoende Granskning

- **Arkitekt (huvudagent):** Bryter ner arbete i tydliga etapper enligt `docs/MASTERPLAN.md` och håller `docs/arch.json`, `docs/ARKITEKTUR.md`, `docs/DECISIONS.md` och `docs/HANDOVER.md` uppdaterade efter varje större leverans. Följ **3:1-rytmen**: efter var 3:e större funktionsleverans körs **1 kort städrunda** utan nya features.
- **Implementation:** Använd underagenter för avgränsade moduler och använd isolerade arbetsytor (`share`/`branch` eller Git worktrees) vid parallellt kodskrivande — särskilt om produktägaren samtidigt kör programmet lokalt. Gemensam kärnstädning görs sekventiellt i ett samordnat spår.
- **Låst godkännandekontrakt & skyddade facit:** Lås 1–3 konkreta godkännandekrav *innan* kod skrivs så målstolparna inte flyttas i efterhand, och bocka av varje krav separat (`[PASS]`/`[FAIL]` med kort bevis) vid granskning. Ta aldrig bort eller försvaga tester eller mätband för att få grönt utan godkänd testplan.
- **Test först & Click-Through UI-skydd:** Skriv ett rött test före ny funktionalitet eller buggrättning. Varje ny synlig knapp, meny, sida eller dialog ska täckas av ett riktigt användarklick-test (automatiskt UI-test) samt relevanta statiska säkerhetstester.
- **Anti-läckage till granskaren:** En oberoende granskare ska aldrig få byggarens egna resonemang, bortförklaringar eller chatthistorik — skicka enbart mål/låsta godkännandekrav, ändringar och verkliga körutdata eller skärmdumpar.
- **Etappvis dubbel oberoende granskning & Release-kvitto (flerstegsplaner):** I varje plan med flera kodetapper ska **varje enskild etapp** avslutas med:
  1. Automatiska tester (inkl. klicktester för nya UI-delar) samt verkligt bevis enligt bevishierarkin (skärmdumpar för allt synligt, annars riktiga kör-/API-utdata).
  2. **Dubbel oberoende granskning:**
     - **Kodgranskare** enligt `.agents/skills/granska-kod/SKILL.md`.
     - **Funktions- & resultatgranskare** enligt `.agents/skills/granska-funktion/SKILL.md` (arbetsflöde, de 6 kritiska frågorna på riktiga skärmdumpar eller verkliga körutdata, tema/språk/behörighetslägen, layout och krav-för-krav-bockning).
  3. Åtgärd av alla P0- och P1-fynd + återgranskning tills båda ger **GODKÄND**.
  4. Uppdaterad dokumentation (`docs/arch.json`, `docs/HANDOVER.md`, ev. `docs/DECISIONS.md`), grönt `scripts/verify-release.ps1` (0 varningar, alla tester gröna, filstorlek `<= 600` rader, 0 hemlighets-/mojibake-träffar, ren start-/loggkontroll) samt en egen `git commit` innan nästa etapp påbörjas.
- **Parallell granskning vid parallella spår (singelspår endast vid sammanslagning):** När flera spår byggs parallellt i isolerade arbetsträd ska dubbel oberoende granskning, rättning och återgranskning köras **parallellt direkt i respektive spår** så fort det spåret blir klart. Endast sammanslagning till `main`, uppdatering av gemensam dokumentation, slutligt `scripts/verify-release.ps1` och etappens commit körs sekventiellt, ett spår i taget.
- **Flaggning av svåra steg:** Inför arkitekturtunga, högrisk- eller kärnkritiska steg — flagga tydligt för produktägaren i förväg så rätt modellnivå kan väljas vid behov.
