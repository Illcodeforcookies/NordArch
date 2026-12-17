# Byggprinciper (First Principles & Kvalitetsspärrar)

1. **Tänk från grunden (first principles):** Härled lösningar från verkliga krav, regler och önskat slutresultat i stället för att lappa på en trasig idé. Efter 2 misslyckade försök på samma idé ska själva idén ifrågasättas.
2. **2-strikes-regeln (angrip förutsättningen):** Efter 2 misslyckade rättningar på samma antagande/test: stanna, skriv ner antagandet och bevisa det direkt innan försök nr 3.
3. **Elaka testfall & grundinvarianter:** Kärnlogik ska alltid testas mot elaka kantfall (tomma indata, extremvärden, specialtecken, å/ä/ö, dubbelklick, korta/långa serier, saknade fält). Grundinvarianter kontrolleras i koden och får aldrig tystas ner.
4. **Testa det användaren ser & förklara varje tal:** Verifiera mot verkliga utdata, summor, bilder och felmeddelanden — aldrig *"ser rimligt ut"*. Varje siffra och avvikelse ska kunna förklaras.
5. **Test/hook slår textregel:** Upprepas en granskningskommentar två gånger ska den göras om till ett automatiskt test eller en hook.
6. **Ta bort före du lägger till & städa säkert:** Håll gränssnitt och kod minimala; rensa död kod och gamla lösningar i samma leverans (först efter kontroll av alla anropare och gröna tester).
7. **Bygg spaken & idempotens:** Automatisera återkommande verifiering med skript eller tester, och se till att omstart av en körning eller beräkning alltid ger exakt samma slutläge.
8. **Avståndsblindhet & låg friktion:** Korta alltid både **användaravståndet** (färre klick, steg och vybyten — åtgärder nära där de används) och **kodavståndet** (färre filer, lager och tunna omslag för samma nytta).
9. **Rivningsmodet:** Våga riva ut en svullen eller lappad lösning och bygga om rakare från blankt papper om helheten blir enklare — lappa aldrig vidare på en trasig grundidé.
