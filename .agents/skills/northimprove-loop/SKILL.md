---
name: northimprove-loop
description: >-
  Projektoberoende 4-takts förbättringsloop för autonom AI-iteration i sandlåda
  (Ögon & Måttband -> Kvalitetslyft -> Riv & Förenkla -> Paritet). Använd för
  valfritt kodprojekt eller autonomous improvement loop in sandbox när en agent
  självständigt ska zooma ut, förbättra och utvärdera utan godkännande-flaskhals.
---

# NorthImprove-loopen (`Ögon & Måttband -> Kvalitet -> Riv & Förenkla -> Paritet`)

Detta arbetssätt styr **autonom, AI-ägd förbättring** för valfritt kodprojekt (UI/app, API/backend, beräkningsmotor eller CLI) utan att någonsin röra projektets skyddade `main`-gren.

## Grundprinciper (gäller varje varv)
- **Röd tråd & Flodtestet:** Pröva varje idé mot projektets slutmål. Driver den direkt mot slutmålet, eller är den en tydlig pusselbit för en framtida S-kurva? Om nej på båda: kassera innan kod skrivs.
- **Avgränsat fokus per varv:** Angrip ett tydligt avgränsat problem per varv så mätning och granskning förblir skarpa — blanda aldrig orelaterade ändringar i samma experiment.
- **Låst godkännandekontrakt & skyddade facit (`--accept` & `protected_paths`):** Ange alltid 1–3 konkreta godkännandekrav med `--accept` i `propose` innan kod skrivs så målstolparna inte flyttas efteråt. Rör aldrig Kompassens skyddade test- eller verifieringsvägar under optimering; `--allow-protected-changes` får bara användas för avsiktligt mätbands- eller testbygge (t.ex. Takt 0) och ska alltid granskas extra noga av Kritikern.
- **Avståndsblindhet & friktion:** Korta alltid både **användaravståndet** (färre klick/steg, åtgärder nära där de används) och **kodavståndet** (färre filer, lager och rader för samma nytta).
- **Rivningsmodet:** Våga riva ut en svullen eller lappad lösning och bygga om rakt från blankt papper om helheten blir renare — lappa aldrig vidare på en trasig grundidé.
- **Frikopplad, separat granskare:** Byggaren får **aldrig** spela kritiker i eget huvud eller själv utfärda `--critic-verdict approved`. En **ny, separat granskningsagent** utan byggarens historik krävs för varje `conclude` som kan behållas (Takt 0-mätbandsvarv, Takt 1, `direct_goal` och Takt 3). Saknar AI-verktyget stöd för separat underagent: pausa före `conclude` och lämna nedanstående underlag till användaren för granskning i en ny, ren session.
- **Granskarmall (anti-läckage — skicka enbart detta):**
  ```text
  Granska experiment <EXP-ID> mot projektets Kompass. Svara exakt med:
  1) dom: approved | rejected, 2) --critic-summary (1-2 meningar), 3) --finding-punkter (eller inga),
  4) en `--accept-check "<nr_eller_krav>=pass|fail[:kort bevis]"` per låst `--accept`-krav.
  Pröva: (a) verklig slutmålsnytta (vetorätt mot kosmetik) & alla låsta `--accept`-krav (*all-pass*), (b) synliga Ögon utan regression,
  (c) äpple-mot-äpple & inga otillåtna ändringar i skyddade facit/tester, (d) hårda golv & Goodhart-spärr, (e) avstånd/enkelhet.
  Underlag (skicka ALDRIG byggarens resonemang): <context> + <före/efter-Ögon & mätetal> + <git diff>
  ```
- **Säkerhet & isolering:** Läs eller exponera aldrig hemligheter (`.env`, nycklar, certifikat), kunddata eller privata databaser; motorn blockerar hemliga filer i sandlådans commit. Skicka aldrig skarpa externa API-anrop i autonoma körningar.

---

## De 4 takterna

### Takt 0 — Ögon & Måttband (Se verkligheten först)
1. **Första gången & `main`-synk:** Är projektet nytt i NorthImprove, kör först `onboard --repo-path <kodbas> --init` och justera med `update-compass`. Hämta alltid `context` (gärna med `--focus <område>` när du redan har ett delområde i sikte) och `xray`. Varnar `context` att `northimprove/evolution` ligger efter `main`, kör `sync-evolution` innan nytt pass. Syna även eventuella **väckta trampstenar** (`stepping_stone`) innan ny kod skrivs.
2. **Skapa "Ögon" enligt bevishierarki:** Gissa aldrig upplevelse ur källkod. Använd högsta tillämpliga nivå:
   1. **Användarens upplevelse (gäller alltid först):** skärmbilder, renderingsrutor eller riktiga användarflöden (obligatoriskt för UI, grafik, spel, webb).
   2. **Verkligt systemutfall:** riktiga API-svar, körutdata eller profilering per delsteg (API:er, beräkningsmotorer, datapipelines).
   3. **Ren text-/testlogg:** räcker **enbart** för rena bibliotek eller kommandoverktyg utan gränssnitt.
3. **Säkra mätband & sandlåde-beroenden:** Kontrollera att projektets test-/mätkommandon klarar en ren Git-worktree (där otrackade beroendemappar som `node_modules` eller `.venv` inte följer med). Saknas pålitliga "Ögon" eller uppdelat måttband: ägna hela första varvet åt att bygga och **låsa mätbandet på `northimprove/evolution`** med `--category quality_lift` (godkänt av separat granskare). Skicka baslinjen via `--after` (eller kör `update-compass` före `evaluate`/`conclude`) och uppdatera Kompassen inför Takt 1 (använd *inte* `s_curve_stepping_stone`).

### Takt 1 — Zooma ut & Lyft Kvaliteten (Värde-svängen)
1. **Syna verkligt utfall först:** Granska Takt 0-ögonen kritiskt och väg in mänskliga synpunkter (`note` ur `context`) med hög prioritet. Vilken rotorsak ger störst hävstång mot slutmålet just nu?
2. **Laga grundbrister & lyft värdet:** Föreslå och bygg i sandlåda (`propose --category quality_lift` + `sandbox-start`). En mindre tillfällig kostnad ovanför hårda golv är tillåten. *(Kortspår: för små, entydiga buggrättningar eller direkta lyft utan behov av Takt 2 kan `--category direct_goal` användas direkt.)*
3. **Avsluta och lås innan Takt 2:** Mät (`evaluate --before ... --artifact ...`), låt separat granskare döma via mallen ovan och avsluta med `conclude` **innan** Takt 2 startar (**Takt 1-referensen**). Faller Takt 1 går man inte vidare till Takt 2.

### Takt 2 — Riv & Bygg Om från Grunden (Förenklings- & Fart-svängen)
1. **Utgångsdörr:** Om Takt 1 redan gjorde koden renare och snabbare utan ny svullnad och ingen tung flaskhals återstår, hoppa över Takt 2 och avsluta varvet.
2. **Tävla med parallella prototyper från Takt 1-referensen:** Starta 2–3 konkurrerande spår (sekventiellt eller via parallella underagenter) med `propose --category simplification --parent-id <Takt 1-ID>` + `sandbox-start`, inklusive en modig *"riv och gör om rakare"*-prototyp: ta bort mellanskikt och kopior, flytta tungt arbete ur frekventa loopar och avbryt tidigt (använd gärna `code-lens` för att hitta onödiga omslag, enanvändnings-hjälpare och vakter).
3. **Mät & ställ sida vid sida:** Kör `evaluate --before <Takt 1-siffror> --artifact ...` i varje sandlåda och jämför med `compare`.

### Takt 3 — Färska Ögon, Paritet & Minne (Verkligheten dömer)
1. **Separat granskningsagent med dubbel baslinje:** Skicka vinnarkandidaten via granskarmallen med enbart `context`, före/efter-bevis mot både **Takt 1-referensen** (noll kvalitetsregression) och **Takt 0-baslinjen** (samlad vinst), samt koddiffen.
2. **Avsluta samtliga spår (`conclude`):**
   - **Vinnaren (`kept`):** Godkänd utan regressioner — slås samman till `northimprove/evolution` (uppdaterar automatiskt `morning_briefing.md` och `river_map.mmd`).
   - **Förlorande spår (`discarded`):** Avsluta varje kvarvarande `simplification`-spår direkt med `conclude --critic-verdict rejected --lesson "..."` utan att slösa separat granskare på spår som ändå kasseras. *(Status `stepping_stone` kräver eget spår med `--category s_curve_stepping_stone`.)*
3. **Rent slutläge & stoppregel:** `main` rörs aldrig och inga bakgrundsprocesser lämnas kvar. Max **2 försök per grundidé**; håll dig inom **passets tak** (t.ex. 1 Takt 1+2-cykel eller 3–5 experiment) och stanna direkt vid tids-/kostnadsgräns.

---

## Snabbreferens (NorthImprove-CLI)
Kör direkt utan extra beroenden via `<NorthImprove>\scripts\northimprove.cmd` (eller `powershell -ExecutionPolicy Bypass -File <NorthImprove>\scripts\northimprove.ps1`), eller med `PYTHONPATH=<NorthImprove>\src` + `NORTHIMPROVE_STATE_DIR=<NorthImprove>\state` och `python -m northimprove` *(valfritt: `pip install -e <NorthImprove>` om `setuptools` finns)*:
```text
northimprove onboard --repo-path <kodbas> [--init]
northimprove update-compass --project-id <id> [--add-protected-path tests/ ...] [--remove-protected-path ...] [--add-metric-rule ...] [--add-metric-cmd ...] [--file-ext .py ...]
northimprove context --project-id <id> [--focus <område>]
northimprove sync-evolution --project-id <id>
northimprove xray --project-id <id> [--ext .py --ext .ps1]
northimprove propose --project-id <id> --title "..." --hypothesis "..." --category <quality_lift|simplification|direct_goal|s_curve_stepping_stone> [--area <område>] [--accept "konkret krav" ...] [--allow-protected-changes] [--no-helps-goal --s-curve-reason "..."] [--parent-id EXP-001]
northimprove sandbox-start --project-id <id> --experiment-id EXP-001
northimprove evaluate --project-id <id> --experiment-id EXP-001 [--before nyckel=tal] [--after nyckel=tal] [--artifact <ögon>]
northimprove compare --project-id <id>
northimprove conclude --project-id <id> --experiment-id EXP-001 [--before nyckel=tal] [--after nyckel=tal] [--run-commands] [--artifact <ögon>] --critic-verdict approved|rejected --critic-summary "..." [--accept-check "<nr>=pass|fail[:bevis]" ...] [--finding "..."] [--lesson "..."]
northimprove abort --project-id <id> --experiment-id EXP-001 [--reason "..."]
northimprove note --project-id <id> --text "..." [--taste --tag <område>]
northimprove memory-add --global --kind lesson --summary "..." [--tag <område>]
northimprove scorecard --project-id <id> [--write]
northimprove dashboard --project-id <id> | --all [--write]
northimprove code-lens --path <kod> | --human <A> --ai <B>
```
- **Mätning & färskhet:** Ange `--before` på första varvet; senare varv ärver baslinjen automatiskt från `--parent-id` eller senaste `kept`. Ändrar du kod efter `evaluate` måste du mäta om före `conclude`.

## Fristående läge (utan NorthImprove-CLI)
Används denna skill i ett projekt utan NorthImprove-motorn: behåll exakt samma **4 takter**, **bevishierarki** och **separata granskarmall**, men ersätt CLI-kommandona med en egen evolutionsgren (`git worktree`), en enkel `EXPERIMENTS.md` för hypotes/baslinje/lärdomar, samt manuell `git diff` + mätetal vid granskning.

## Röda flaggor (stoppa och rätta direkt)
- Att byggaren själv spelar kritiker eller godkänner egna ändringar utan ny, separat granskare.
- Att optimera kod innan pålitliga "Ögon" och delstegat måttband finns, eller kalla en ren testlogg för "Ögon" i ett UI-/grafikprojekt.
- Att börja Takt 2 innan Takt 1 har låsts via `conclude`, eller lämna öppna sandlådor (`running`) efter avslutat pass.
- Att arbeta på en gammal evolutionsgren utan `sync-evolution` när `main` gått vidare, eller ändra kod efter `evaluate` utan att mäta om.
- Att jämföra mätetal mellan olika indata eller lappa vidare efter 2 misslyckanden i rad.
- Att läsa/committa hemligheter, kunddata eller skicka skarpa externa API-anrop i autonoma körningar.
