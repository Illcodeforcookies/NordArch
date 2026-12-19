# AGENTS.md — NordArch

## Roll & språk
- Svara kort och tydligt på **svenska** utan onödig kodjargong. Produktägaren kodar inte själv.
- Huvudarkitekt bryter ner arbetet enligt `docs/MASTERPLAN.md`, håller `docs/HANDOVER.md` aktuell och samordnar underagenter för implementation samt oberoende granskning mot `docs/arch.json`, `docs/ARKITEKTUR.md` och testerna.

## Absoluta regler
1. **Känslig data & hemligheter:** Inga riktiga kunddata, personuppgifter, hemliga nycklar (`.env`, `*.pem`, `*.key`, API-tokens m.fl.), lokala testdata (`tests/data/lokal/`) eller upphovsrättsskyddade referensfiler får läggas i kod, tester, commit-meddelanden eller Git.
2. **Skyddade mappar:** Hela `D:\Projects\NordCivil`-familjen (`D:\Projects\NordCivil` samt alla `D:\Projects\NordCivil-*`-mappar — vårt mest kritiska projekt, får **aldrig** röras förrän NordArch är färdigt), samt `D:\Projects\NorthImprove`, `D:\Projects\NordPillar`, `D:\Projects\_ProjektMall` och `D:\Projects\_Ideer`. Vid Fas 1-verifiering läses `NorthImprove` och `NordPillar` strikt skrivskyddat och alla fällor körs i isolerade tempkopior.
3. **Arkitektur & First Principles:** **`docs/arch.json`** är NordArchs officiella, maskinläsbara enda sanning för zoner, tillåtna beroenden, taggregler (`forbid_tag_deps`) och byggkloss-karta (kompletterad med översikten i `docs/ARKITEKTUR.md`). Inga cirkelberoenden, noll dubbelkod och inget dolt globalt muterbart tillstånd i beräkningskärnan.
4. **Kultur & Teckenkodning:** Håll konsekvent användarkultur (svensk visning) och maskinneutral formatering (`Invariant` / ISO-format) i filer, JSON, API och loggar. Använd alltid UTF-8 utan trasiga svenska tecken (mojibake).
5. **Licenser:** Endast tillåtna öppna licenser (MIT, BSD, Apache-2.0, Boost, ISC). Ingen GPL, LGPL eller EPL (t.ex. ELK/Graphviz) utan uttryckligt godkännande. Dokumentera nya tredjepartsberoenden direkt i `THIRD_PARTY_NOTICES.md`.
6. **Diskstruktur & Ordning:** Håll all projektkod i `D:\Projects\NordArch` (eventuella worktrees i `D:\Projects\NordArch-Worktrees` och Cargo-cache i `D:\.cargo`) och skriv aldrig projektfiler till `C:\`. Följ reglerna i `.agents/rules/`.
