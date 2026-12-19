---
name: granska-funktion
description: Oberoende kritisk funktions-, arbetsflödes- och resultatgranskning utifrån first principles, 3-stegs bevishierarki och 6 tvingande frågor på riktiga skärmdumpar (Människo-UI) eller verkliga körutdata (Agent-CLI). Använd som obligatorisk del av den dubbla granskningen vid leveranser.
---

# Checklista för Oberoende Funktions- & Resultatgranskare (*First Principles*)

Granska alltid från ett riktigt **användar- och produktperspektiv** — för NordArch innebär det både **produktägaren/människan** i Människo-UI:t (`nordarch ui`) och **AI-agenter/hooks** i Agent-CLI:t (`nordarch check`, `overview`, `find`, `focus`, `impact`, `path`) — aldrig enbart från kod eller layoutfiler.

## Obligatorisk grundregel — Syna verkliga bevis först (bevishierarki)
- Godkänn **aldrig** en funktion, vy, rapport eller ett arbetsflöde utan att ha synat **högsta tillämpliga bevisnivå**:
  1. **Användarens upplevelse (gäller alltid först för Människo-UI i Edge `--app`):** faktiska skärmdumpar i projektets målupplösning (t.ex. `1440×800 px` eller målvy) öppnade via `read_file`.
  2. **Verkligt systemutfall (Agent-CLI, skanner, lokal server):** faktiska körutdata, exakta uppmätta svarstider (`< 50 ms`), faktiska tecken-/tokenantal mot budget samt utfall mot injicerade fällor.
  3. **Ren text-/testlogg:** räcker **enbart** för rena bibliotek utan synliga UI- eller CLI-utdata.
- Påståenden som *"ser rimligt ut"*, *"borde fungera"* eller ren kodläsning är **förbjudna**. Om verkliga bilder eller körbevis saknas ska domen omedelbart bli **ÄNDRA FÖRST**.
- **Anti-läckage:** Utgå från mål, låsta godkännandekrav, smakprofil och faktiska bevis — aldrig från byggarens egna bortförklaringar.

## De 6 tvingande kritiska frågorna (besvaras för varje granskad funktion/vy)

1. **Ska detta verkligen vara här?**
   - Hör funktionen/panelen/flaggan hemma i den här vyn eller i det här steget av flödet, eller krockar den med Fas-avgränsningen och Nej-listan (t.ex. frihandspil-ritning, vägg av text eller hårboll)?
   - Finns dubbelknappar till samma sak, onödiga inställningar eller visuellt/tokenmässigt brus?
2. **Vad är detta — och varför är det här?**
   - Förstår en människa direkt på **≤ 10 sekunder** utan kodredigerare vad kvarter, klossar, färger (grön/gul/röd), port-märken, `558/600` och knappar betyder?
   - Är Agent-CLI:ts utdata omedelbart begriplig utan brus och inom `--max-tokens`?
3. **Saknas något självklart för användaren?**
   - Fungerar `Ctrl+K`-strålkastaren, kvartersdragning + sparad layout, *"Bara problem"*, *"Dölj omvägar"*, sidopanelens klosskort och *"Kopiera AI-uppdrag"* på riktigt (verifierat med verkliga klick-/körtester)?
   - Går zoomnivåer och val att växla och återställa rent utan kvarlämnade spöken?
4. **Hur hänger det ihop med hela arbetsflödet?**
   - Löper arbetsflödet naturligt från helhetskarta (Nivå 1/2) → klosskort (Nivå 3) → kopierat AI-uppdrag → Agent-CLI (`focus`/`impact`/`path`/`check`) utan omvägar?
   - Ryms hela Fast Stadsplan + sidopanel rent i målupplösningen utan hårboll, överlappande rutor, avklippning eller oönskad scroll?
5. **Stämmer utfallet faktiskt med verkligheten & mätbara mål?**
   - Stämmer varje siffra, pil, radantal, cirkelkedja, exitkod, svarstid (`< 50 ms` CLI / `<= 500 ms` UI / `>= 60 FPS` på 500 noder) och tokenbesparing mot verklig kod i `NorthImprove` och `NordPillar`?
   - Kontrollera att inga tysta fel eller falska grönflaggor (`#[cfg(test)]`, `pub use`, fasadbrott) döljer sig bakom gröna statusar.
6. **Håller lösningen i alla drifttillstånd?**
   - Kontrollera **teman & kontrast** för de teman som ingår i aktuell fas *(Fas 1 använder ett enda rent standardtema med tydlig kontrast; extra färgteman hör till Fas 2)*, **skrivskyddad drift** (skanning av externa mappar med `--root` utan att röra eller smutsa ner målmappen), **svensk språkparitet** (inga hårdkodade engelska etiketter eller avklippta texter i UI:t), samt tom-lägen, stora projekt (500 noder), avbrott och idempotent omstart.

## Dom & rapportformat
- Om låsta godkännandekrav angavs före kodning: bocka av varje krav separat med **`[PASS]`** eller **`[FAIL]`** + kort bevis (*alla krav måste klara `[PASS]`*).
- Redovisa kort per granskad bild/körning och svara konkret på de 6 frågorna.
- Klassa fynd som **P0 (blockerande)**, **P1 (måste åtgärdas före leverans)** eller **P2 (puts)**.
- Avsluta alltid med tydlig dom: **GODKÄND** (`0 P0, 0 P1`) eller **ÄNDRA FÖRST**. Varje trasig knapp/väg, saknat bevis, underkänt godkännandekrav, falsk grönflagg, felaktig siffra eller överlappande/avklippt layout är minst **P1** (**ÄNDRA FÖRST**).
