# AGENTS.md — Projektregler

## Roll & kommunikation
- Svara kort och tydligt på **svenska** utan onödig kodjargong. Produktägaren kodar inte själv.
- Huvudagenten samordnar avgränsade implementationsspår och dubbel oberoende granskning (kod + funktion/bild).
- Alla detaljerade arbets- och kvalitetsregler ligger i `.agents/rules/` (`01-projekt-och-sakerhet.md`, `02-arkitektur-och-kvalitet.md`, `03-granskning-och-rytm.md`, `04-byggprinciper.md`).
- Systemkarta & nuläge: `docs/arch.json`, `docs/MASTERPLAN.md`, `docs/HANDOVER.md` och `docs/DECISIONS.md`.

## Projektstruktur & grundspärrar från dag 1
Håll varje modul ren från början (låst i arkitekturtester + `.agents/hooks/write-safety-guard.ps1`):
- **Funktionsmappar (`Features/<Funktion>/`)** i stället för platta `Views/`-/`ViewModels/`-högar — **0** korsberoenden mellan syskonmappar, hård spärr vid **40 filer/mapp** (mjuk koll ~20–25) och max **40 publika medlemmar** per ViewModel/Controller.
- **0** cirkelberoenden, **0** tomma `catch`-/`except: pass`-block, **0** ohanterade `async void`-händelser.
- **0** re-entrancy-/suppress-flaggor (`_suppress*`, `_isUpdating*`, `_isSyncing*`, `_skip*`, `_ignore*`) — använd explicit tillståndsmaskin eller enkelriktat flöde.

## Miljöportabilitet
- Hårdkoda aldrig maskinspecifika absoluta sökvägar i skript, hooks eller tester. Härled reporoten dynamiskt (`$PSScriptRoot` / relativa sökvägar) så lokal dator och CI/molnmiljö fungerar likadant.
- Håll byggcacher på projektets valda cacheplats och arbetskopian ren från genererat skräp.

## Arkitektur & Token-snål navigation (NordArch)
- Före ändring eller läsning av många källfiler: fråga `nordarch` först:
  - Starta uppgift (klossar, kontrakt, dokument, tester): `nordarch task "<fråga>" [--limit N]`
  - Kompakt karta: `nordarch overview`
  - 1-anrops startbrief för en kloss: `nordarch brief <kloss|fil>`
  - Hitta kloss, symbol eller dokument: `nordarch find <ord>`
  - Detaljer / publika signaturer / anropare: `nordarch focus <kloss>` | `nordarch api <kloss|fil>` | `nordarch refs <symbol>`
  - Sprängradie, tillåten pil & exakta symboler: `nordarch impact <kloss>` | `nordarch path <A> <B>` | `nordarch why <A> <B>`
  - Aktivt uppdragslås (omfångsvakt): `nordarch mission start|show|check|clear`
  - Simulera före kodändring (noll diskändringar): `nordarch whatif move <kloss> <zon>` | `nordarch whatif edge <A> <B>`
  - Åtgärdsplan & delningsförslag: `nordarch plan [--limit N]` | `nordarch split <kloss> [--groups N]`
  - Riktad felsökning: `nordarch dataflow` | `nordarch state [kloss]` *(använd `--kind flags` bara vid felsökning av flagg-kluster, inte som ständigt stopp)*
  - Städkoll, hetta & riskradar: `nordarch cleanup` | `nordarch heat [--days 30|90]` | `nordarch hotspots [--days 30|90]`
  - Dubblettkoll (lokalt, Lager 1): `nordarch dupes [--file <fil>] [--base main]` *(undantag: `nordarch dupes allow|restore <nyckel>`)*
  - Flöden, kantfall, Git-diff & granskning: `nordarch flow [id]` | `nordarch matrix --gaps` | `nordarch diff --base main --strict` | `nordarch review --base main --strict`
  - Föreslå lärdomar utan att röra `docs/arch.json`: `nordarch proposal add learning <kloss> --rule "..."`
  - `meta.exclude_paths` (`nordarch exclude`) används enbart för tredjeparts- eller genererad kod — aldrig för egen kod.
- Läs alltid de faktiska filerna du ändrar före redigering — kontrakt och sammanfattningar ersätter inte källkod.
- Före commit eller leverans ska `nordarch check --strict`, `nordarch diff --base main --strict` och `nordarch review --base main --strict` ge exit `0`.
