# 04 — Byggprinciper (First Principles & Kvalitetsspärrar)

1. **Tänk från grunden (first principles):** Härled lösningar från verkliga krav, invarianter och önskat slutresultat i stället för att lappa på en trasig idé. Efter 2 misslyckade försök på samma spår ska själva idén ifrågasättas.
2. **2-strikes-regeln (angrip antagandet):** Efter 2 misslyckade rättningar på samma antagande eller test: stanna upp, skriv ner antagandet och bevisa det direkt innan försök nr 3.
3. **Elaka testfall & grundinvarianter:** Testa alltid tomma indata, extremvärden, degenererade data, specialtecken, å/ä/ö, dubbelklick och saknade fält. Kontrollera grundinvarianter i koden och tysta dem aldrig.
4. **Testa det användaren ser & förklara varje tal:** Verifiera mot verkliga utdata, summor, skärmdumpar och felmeddelanden — aldrig *"ser rimligt ut"*. Varje siffra och avvikelse ska kunna härledas och förklaras.
5. **Test eller hook slår textregel:** Upprepas en granskningskommentar två gånger ska den göras om till ett automatiskt test eller en hook.
6. **Ta bort före du lägger till & städa säkert:** Håll gränssnitt och kod minimala. Rensa död kod, ersatta vyer och gamla fallbacks i samma leverans (efter kontroll av alla anropare och gröna tester).
7. **Bygg spaken & idempotens:** Automatisera återkommande kontroller med skript eller tester. En omkörd import, skanning, byggning eller beräkning ska alltid ge exakt samma slutläge.
8. **Korta avstånd & rivningsmod:** Korta både **användaravståndet** (färre klick, dialoger och vybyten) och **kodavståndet** (färre lager och tunna omslag). Våga riva ut en svullen eller lappad lösning och bygga om rakare från grunden när helheten blir enklare.
