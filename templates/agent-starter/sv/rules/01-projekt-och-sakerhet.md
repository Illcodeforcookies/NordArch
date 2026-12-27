# 01 — Projekt-, integritets- & säkerhetsregler

- **Tydlig kommunikation:** Svara kort och begripligt utan onödig kodjargong. Redovisa fakta, avvägningar och verkliga bevis rakt och ärligt.
- **Portabel arbetsyta & cache:** Härled sökvägar dynamiskt från reporoten (`$PSScriptRoot` eller relativa sökvägar). Håll byggcacher på projektets valda plats och sprid aldrig lösa projektfiler utanför arbetsytan.
- **Skrivskyddade referensmappar:** Behandla externa referensprojekt, specifikationer och standardbibliotek som strikt skrivskyddade. Ändra dem aldrig, kopiera aldrig in upphovsrättsskyddad text i repot och lägg dem aldrig i Git.
- **Hemligheter & kunddata:** Lägg aldrig in riktiga kundnamn, personuppgifter, API-nycklar, tokens, privata nycklar (`.env`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `credentials.json`), lokala testdata eller verkliga produktionskoordinater/-poster i kod, tester, commits, skärmdumpar eller rapporter.
- **Git-hygien:** Kör aldrig force-push, `--no-verify` eller direkt push till skyddade grenar (`main`/`master`). Använd funktions- eller uppladdningsgrenar.
- **Anonymiserad lokal felsökning (skrivskyddat):** När ett fel i verklig data inte går att bedöma utifrån skärmdumpar kan agenten be om lokal sökväg och inspektera filen **strikt skrivskyddat**, omräknat till relativa/anonymiserade mått. Riktiga indatafiler får aldrig ändras eller kopieras in i repot, och namn, sökvägar eller råa poster får aldrig skrivas ut i kod, tester, commits eller rapporter.
