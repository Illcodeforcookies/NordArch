# Projekt & Språk

- Svara kort, tydligt och utan onödig kodjargong på **svenska**. Produktägaren kodar inte själv.
- Arbetsytan är `D:\Projects\NordArch` (eventuella worktrees i `D:\Projects\NordArch-Worktrees` och Cargo-cache i `D:\.cargo`).
- Skriv **aldrig** projektkod, cache eller temporära projektfiler till `C:\`.
- Skrivskyddade mappar får **aldrig** ändras, kopieras in i repot eller läggas i Git:
  - Hela `D:\Projects\NordCivil`-familjen (`D:\Projects\NordCivil`, `NordCivil-Admin`, `NordCivil-Civil3D`, `NordCivil-Ref`, `NordCivil-Rules`, `NordCivil-Testdata`, `NordCivil-Testdata-Arbete`, `NordCivil-Worktrees` samt ev. nya `NordCivil-*` — vårt mest kritiska projekt, får inte röras förrän NordArch är färdigt)
  - `D:\Projects\NorthImprove`
  - `D:\Projects\NordPillar`
  - `D:\Projects\_ProjektMall`
  - `D:\Projects\_Ideer`
  *(Obs: Vid Fas 1-verifiering läses `NorthImprove` och `NordPillar` strikt skrivskyddat via `--root`/`--arch` med cache i temp/eget utrymme; alla injicerade fällor körs enbart i isolerade tempkopior.)*
- Lägg **aldrig** in riktiga kundnamn, personuppgifter, hemliga data, API-nycklar, lösenord, lokala kundfiler (`tests/data/lokal/`, `.env`, `*.pem`, `*.key`) eller `.nordarch/` i kod, tester, commits eller rapporter.
