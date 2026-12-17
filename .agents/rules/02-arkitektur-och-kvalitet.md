# Arkitektur, Determinism & Kodkvalitet

- Följ den acykliska beroendelistan, taggreglerna (`forbid_tag_deps`) och den **levande Byggkloss-kartan** i **`docs/arch.json`** (kompletterad av `docs/ARKITEKTUR.md` och kontrollerad av `nordarch check --strict` så snart binären finns).
- **En sanning per byggkloss (Noll dubbelkod):** Kontrollera alltid `docs/arch.json` (eller `nordarch find`) *före* ny kod. Dubbelkoda aldrig en befintlig gemensam byggkloss (hjälpfunktioner, formatering, validering, skanning, export, filsparning osv.) — återanvänd eller utöka den officiella klossen och uppdatera `docs/arch.json` i samma leverans när en ny gemensam kloss tillkommer.
- **Riktig modularitet:** Undvik växande "jätteklasser" och konstgjorda filuppdelningar av samma stora enhet — bryt i stället ut fristående, avgränsade tjänster, moduler eller delkomponenter med tydligt ansvar.
- **Determinism & isolering:** Inget muterbart globalt tillstånd i beräknings- eller analyslogik. Sortera utdata deterministiskt så att samma indata alltid ger exakt samma utdata (oberoende av trådar eller körordning).
- **Prestanda & minne:** Undvik onödiga minnesallokeringar och strömma stora datamängder i stället för att läsa in allt i onödan (krav i NordArch: `< 50 ms` för CLI och `>= 60 FPS` vid 500 noder).
- **Kultur & filformat:** Skilj tydligt på visning för användaren (svensk formatering) och maskinläsbara format (`docs/arch.json`, JSON, CLI-utdata, API och loggar med fast punkt/ISO-format).
- **First principles & ren kod:** Laga grundorsaken i stället för att lappa symptom. Håll egna käll- och UI-filer (`src/` och `ui/`) under **~600 rader**, lägg ny logik i nya avgränsade filer, förbjud tomma/tysta `catch`-block och skriv bara kommentarer för *varför* (aldrig långa regeltexter som kommentarer).
- **Licenser:** Endast MIT, BSD, Apache-2.0, Boost eller ISC. GPL, LGPL och EPL (t.ex. ELK/Graphviz) är förbjudna. Nya tredjepartsbibliotek dokumenteras direkt i `THIRD_PARTY_NOTICES.md`.
