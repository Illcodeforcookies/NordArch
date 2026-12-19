---
name: utforska-forst
description: >-
  Universell 5-stegs utforskning före handling (bredda -> syna kritiskt -> gör
  synligt -> spika vad före verktyg -> minsta Go/No-Go-prov). Använd innan kod,
  lösning eller teknikval låses vid nya produkter/verktyg/spel, sega felsökningar
  eller forskning/utredningar — inte för små, självklara uppgifter.
---

# Utforska Först (Tänk & Syna innan du bygger eller beslutar)

Denna skill motverkar AI:s vanligaste reflex: att rusa från första meningen rakt in i *en* lösning, välja teknik direkt och börja koda innan riktningen, grundorsaken eller värdet faktiskt sitter.

---

## 0. 2-sekunders storlekskoll (skala alltid rätt)
- **Tydligt, litet & självklart** *(t.ex. en vanlig enkel miniräknare, ett litet skript eller en entydig småfix)*: **Hoppa över hela skillen** — sätt igång direkt!
- **Öppet, nytt, knepigt eller dyrt att gissa fel** *(t.ex. ny produkt/app/spel, ett segt fel som överlevt 2 rättningsförsök, stort vägval eller forskning/utredning)*: **Kör de 5 stegen nedan i ordning — utan att skriva produktionskod förrän Steg 4 är avstämt.**

---

## De 5 stegen (helt domän- och teknikoberoende)

### 1. Bredda först *(lås aldrig första tanken)*
- Ta fram **minst 3 verkligt olika spår** från blankt papper (gärna via oberoende parallella perspektiv så spåren inte färgar varandra):
  - *Bygga nytt:* 3–6 olika grepp, användarupplevelser eller lösningar (t.ex. för en smart miniräknare: klassiska knappar vs. uträkningsremsa med kommentarer vs. enhetsmedvetet anteckningsblock).
  - *Felsöka:* 3+ skilda grundorsakshypoteser — inte bara närmaste symptomet.
  - *Forska / utreda:* 3+ olika skolor, datakällor eller lösningsmönster.

### 2. Syna kritiskt & skriv Nej-lista
- Utmana varje spår hårt från *first principles* (gärna med en separat, skeptisk granskningsröst):
  - Vad är det **verkliga kärnproblemet** eller den bärande konflikten?
  - Var faller idén eller hypotesen platt i praktiken?
  - Skriv en kort **Nej-lista** på fällor, omvägar eller felspår som förbjuds från Dag 1.

### 3. Gör det synligt före beslut *(visa — beskriv inte bara)*
- Ställ 2–3 heta alternativ **sida vid sida i konkret, synlig form** och stäm av med användaren innan något låses:
  - *Bygga nytt:* Enkla stilprover, skisser, mockups eller en sammansmält målbild så man *ser* och *känner* riktningen.
  - *Felsöka:* Mätdata, tidslinje, loggbevis eller minsta reproducerbara fällbild.
  - *Forska / utreda:* Skarp jämförelsetabell, diagram eller konkret räkneexempel på verkliga fall.
- **One-Page-knepet (för system & samband):** Skilj tydligt på *känslobild* och *funktionskarta*. Samla hellre samband på **en enda visuell sida** (planritning med utpekningar, top-down-matris för alla kombinationer, eller ett tids-/flödespartitur med titel, datum och luft) än i långa textväggar eller utspridda undersidor.

### 4. Spika *vad* och *varför* — välj verktyg allra sist
- Iterera kärnan (mål, användning, avgränsning, slutresultat) tillsammans med användaren tills den känns självklar.
- **Först därefter** härleds kodspråk, bibliotek, datastruktur, motor eller åtgärdsplan direkt ur kraven — aldrig av gammal vana.

### 5. Minsta skarpa prov (Go/No-Go före stor insats)
- Definiera det **minsta möjliga provet** som på riktigt kan **bevisa eller fälla** idén innan stor tid läggs på grafik, struktur eller kringfunktioner:
  - *Bygga nytt:* En ful, avskalad miniprototyp med bara kärnan och ett tydligt Go/No-Go-kriterium på verklig användning.
  - *Felsöka:* Ett minimalt, isolerat rött test som bevisar rotorsaken (och blir grönt efter minsta rena fix).
  - *Forska / utreda:* Ett litet skarpt motprov eller experiment som testar slutsatsen.

---

## Röda flaggor (bromsa direkt)
- Att börja skriva kod, skapa mappar eller välja teknik/motor innan kärnan och alternativens avvägningar är avstämda.
- Att presentera bara *en* lösning som "självklar" vid en öppen fråga.
- Att lägga tid på tung förstudie för en liten, självklar uppgift som borde gjorts direkt.
- Att nöja sig med vaga adjektiv i text när en skiss, tabell, bild eller mätning kan visa skillnaden på tre sekunder.
