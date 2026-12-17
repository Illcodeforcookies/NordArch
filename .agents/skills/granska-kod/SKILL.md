---
name: granska-kod
description: Oberoende kodgranskning mot docs/arch.json, docs/ARKITEKTUR.md, first principles, determinism, minne, kultur, filstorlek, dubbelkod och säkerhetsregler. Använd före varje större leverans eller sammanslagning.
---

# Checklista för Oberoende Kodgranskare

Granska alla ändrade och nyskapade filer strikt mot följande punkter och lämna en kort, tydlig dom (**GODKÄND** eller **ÄNDRA FÖRST**):

1. **Arkitekturlås (`docs/arch.json` & `docs/ARKITEKTUR.md`):** Inga otillåtna zon- eller modulberoenden, inga cirkelberoenden, inga sidovärldsbrott (`forbid_tag_deps`), inga fasadbrott och inga förbjudna bibliotek. När `nordarch` finns byggt ska `nordarch check --strict` gå rent.
2. **First principles & grundinvarianter:** Är rotorsaken löst utan symptom-lappning? Kontrolleras grundinvarianter utan att sväljas tyst?
3. **Determinism & trådsäkerhet:** Inget muterbart globalt tillstånd i beräknings- och analyslogiken, ingen slumpmässig eller osorterad utdata (t.ex. `HashMap`-iterationsordning i JSON eller CLI-svar), inga delade tempfiler. Samma indata ger alltid exakt samma resultat.
4. **Elaka testfall & förklarade tal:** Finns skarpa/elaka kantfall (tomma indata, `#[cfg(test)]`-moduler, `pub use`-re-exporter, UTF-8 med å/ä/ö, 500 noder, felaktiga fält) och tester på användar- samt agentsynliga siffror och tokenbudgetar?
5. **Kultur & teckenkodning:** Korrekt åtskillnad mellan användarvisning (svensk formatering i UI) och maskinformat (`docs/arch.json`, kompakt CLI-utdata, JSON/API/loggar). Inga trasiga svenska tecken (UTF-8 mojibake).
6. **Minne & kodhygien:** Egna käll- och UI-filer i `src/` och `ui/` är `<= ~600` rader, inga tomma/tysta `catch`-block eller tysta `let _ = ...` som sväljer riktiga fel, inga gamla fallbacks som lämnats kvar, och kommentarer bara för *varför*.
7. **Säkerhet & licenser:** Inga hemligheter, privata nycklar, API-tokens, riktiga kunddata eller filer/kopior från skyddade mappar (`NordCivil*`, `NorthImprove`, `NordPillar`, `_ProjektMall`, `_Ideer`) i kod, tester eller Git. Nya tredjepartspaket dokumenterade i `THIRD_PARTY_NOTICES.md` med godkänd licens (MIT/BSD/Apache-2.0/Boost/ISC; **ingen GPL/LGPL/EPL**).
8. **Byggkloss-kartan & noll dubbelkod (`docs/arch.json`):** Kontrollera ändrade/nya filer mot `blocks[]` i `docs/arch.json`. Ge **ÄNDRA FÖRST (P0/P1)** om leveransen dubbelkodar en befintlig gemensam byggkloss, växer en gammal jättefil i stället för att bryta ut en avgränsad modul, eller inför en ny delad byggkloss utan att uppdatera `docs/arch.json`.
9. **Borttagning av ersatt kod & skyddade tester:** När en leverans ersätter en vy, funktion eller motor MÅSTE den ta bort den gamla koden och uppdatera gamla tester i samma leverans. Ge **ÄNDRA FÖRST (P0/P1)** om övergiven kod lämnas kvar, eller om befintliga tester/facit försvagats utan godkänd testplan.
10. **Storbildsfråga — Skuld, bakvägar & parallell funktionalitet (obligatorisk P1-spärr):** Ställ alltid kontrollfrågan:
    *"Har leveransen ökat teknisk skuld, använt en bakväg runt en arkitekturregel eller byggt parallell funktionalitet utan att ta bort gammal?"*
    Svaret **"Ja"** ger **ÄNDRA FÖRST (P1)** och blockerar leverans tills det är åtgärdat.
11. **Verifiering:** Fullt bygge (0 varningar med `clippy -D warnings`) och hela testsviten körd efter senaste ändring med 0 fel.

## Dom & rapportformat
- Granska enbart mot mål, arkitektur, ändringsdiff och verkliga testutdata — lita aldrig på byggarens egna sammanfattningar.
- Klassa eventuella fynd som **P0 (blockerande)**, **P1 (måste åtgärdas före leverans)** eller **P2 (puts)**.
- Avsluta alltid med tydlig dom: **GODKÄND** (`0 P0, 0 P1`) eller **ÄNDRA FÖRST**.
