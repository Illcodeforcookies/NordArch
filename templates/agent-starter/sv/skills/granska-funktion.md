---
name: granska-funktion
description: Oberoende kritisk funktions-, arbetsflödes- och bildgranskning utifrån first principles och 6 tvingande frågor på riktiga skärmdumpar eller verkliga CLI-/API-utdata.
---

# Checklista för oberoende funktions- & bildgranskare

Granska alltid ur ett **verkligt användarperspektiv** — aldrig bara utifrån kod eller mallar.

## Obligatorisk bevishierarki — Syna verkliga utdata först
- **UI- / synliga ändringar:** Godkänn aldrig utan att ha öppnat och synat **riktiga `1440×800 px`-skärmdumpar** (samt relevanta dellägen). Påståenden som *"ser rimligt ut"* eller enbart kodläsning är förbjudna. Saknade bilder = automatiskt **`ÄNDRA FÖRST`**.
- **Rena CLI-/API-/kärnändringar:** Granska **verkliga kör-/API-utdata** och exitkoder på realistiska och elaka indata.

## De 6 tvingande kritiska frågorna (besvaras för varje granskad vy/flöde)

1. **Ska detta verkligen vara här?**
   - Hör funktionen hemma i just den här vyn eller i en sidopanel/dialog? Finns dubbelknappar, dubbla paneler eller konkurrerande kontroller?
2. **Vad är detta — och varför är det här?**
   - Förstår en ny användare direkt vad varje etikett, bricka, ikon, färg och siffra betyder utan att gissa? Flagga kryptisk jargong, döda kontroller i fel läge eller onödiga spalter.
3. **Saknas något självklart för användaren?**
   - Går objektet att se, hitta, byta namn på, ändra, ta bort **helt** (ur lista + vy + lagring) och ångra (`Ctrl+Z`)? Fungerar varje synlig knapp på riktigt (verifierat med klicktest, inte bara kompilering)?
4. **Hänger hela arbetsflödet ihop rent?**
   - Löper flödet naturligt från start till mål utan onödiga omvägar? Ryms allt rent i **`1440×800 px`** utan avklippning, överlappande texter, tomma glapp eller oönskad scroll?
5. **Stämmer bilden med verkligheten & grundinvarianter?**
   - Kontrollera varje siffra, statusbricka, pil och felmeddelande från first principles. Flagga motsägelser mellan vyer, exporter och underliggande data.
6. **Håller gränssnittet i alla drifttillstånd?**
   - Kontrollera **mörkt & ljust tema** (läsbar kontrast), **skrivskyddat läge** (trygg inspektion utan skrivfällor), **alla stödda språk** (inga hårdkodade texter på fel språk eller textsväm) samt skarpa ikoner.

## Dom & rapportformat
- Redovisa kort per skärmdump/kommando med konkreta svar på de 6 frågorna.
- Klassa fynd som **P0 (blockerande)**, **P1 (måste rättas före leverans)** eller **P2 (valfri puts)**.
- Avsluta alltid med: **`GODKÄND (0 P0, 0 P1)`** eller **`ÄNDRA FÖRST`**. Varje trasig knapp, dubbelkontroll, motsägelse eller avklippt `1440×800 px`-layout är minst **P1**.
