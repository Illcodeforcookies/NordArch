# NordArch

*Read this in [English](README.md).*

**Lokalt, deterministiskt arkitekturverktyg som ger en tydlig överblickskarta över kodprojekt för människor och snabba, exakta svar för AI-agenter — utifrån en enda gemensam sanning.**

![NordArch Fast Stadsplan](docs/assets/screenshot-map.png)

NordArch läser din kodbas lokalt och jämför verkligheten mot en enkel, maskinläsbar arkitekturfil (`docs/arch.json`). Resultatet presenteras både i ett rent, byggfritt fönstergränssnitt för människor och via ett blixtsnabbt kommandoradsverktyg (CLI) för AI-agenter och CI.

---

## Varför NordArch?

- **En enda sanning (`docs/arch.json`):** Zoner, tillåtna beroenden, sidovärldsregler, flödesbudgetar, byggklossar och kantfall definieras på ett enda ställe.
- **Två gränssnitt mot samma karta:**
  - **Människo-UI (`nordarch-app` / `nordarch ui`):** En 10-sekunders One-Page-överblick utan hårboll, byggd i ren HTML5 Canvas utan Node.js eller Electron.
  - **Agent-CLI (`nordarch`):** Deterministiska, token-snåla svar på millisekunder (~7 ms) så att AI-agenter hittar rätt byggklossar och håller sig inom arkitekturens regler.
- **100 % lokalt och skrivskyddat som standard:** Förhandsvisa vilken kodmapp som helst med ett klick utan att en enda fil skapas eller ändras i projektet.

---

## Huvudfunktioner

- **4 interaktiva linser:** Växla direkt mellan **Karta**, **Flöden**, **Kantfall** och **Byggklossar**.
- **Flera programmeringsspråk:** Exakt AST-analys i ren Rust för **Rust**, **TypeScript/JavaScript**, **Python**, **C#** (`.sln`, `.csproj`, Avalonia `.axaml`) och **SQL (SQLite/PostgreSQL)**.
- **Mapputforskare & 1-klicks förhandsvisning:** Bläddra mellan lokala projekt och öppna valfri kodmapp i skrivskyddat förhandsvisningsläge — även om projektet saknar `docs/arch.json`.
- **Leverans- & kontraktsvakt (`review`):** Jämför arbetskopian mot en Git-baslinje med trafikljusutlåtande, kontraktsdiff, nya fynd, nya beroenden, testtäckning och 1-klicks bakläxe-uppdrag till AI:n.
- **Riskradar (`hotspots`):** Prioriterar deterministiskt var nästa timme gör störst nytta genom att väga samman ändringshetta, sprängradie, storlek, testluckor och arkitekturfynd.
- **Klickbara pilar (`why`) & Städkoll (`cleanup`):** Klicka på valfri pil för att se exakt vilka filer och symboler som skapar beroendet, eller granska troligen oanvända filer, publika delar och utgående klossar samlat.
- **Ändringshetta & dolda Git-kopplingar (`heat`):** Visa vilka klossar som ändras oftast (30/90 dagar) och upptäck klossar som ändras ihop i Git utan en direkt kodpil.
- **Undanta tredjeparts- och genererad kod:** Hoppa över importerade tredjepartsbibliotek eller genererade mappar via `meta.exclude_paths`, `nordarch exclude add|remove` eller 1-klicks **Undanta mapp** i gränssnittet — utan att tappa automatisk drift-upptäckt för resten av projektet.
- **Morgonfack & teman:** Granska AI-förslag (nya klossar, lärdomar, undantag) med ett klick, välj bland 7 inbyggda färgteman (*Obsidian Charcoal*, *Nordic Paper*, *Högkontrast*, *Färgblind* m.fl.) och exportera kartan till **PNG** / **SVG**.

---

## Visuell förhandsvisning

| Ändringshetta & dolda Git-kopplingar | Riskradar (Hotspots) |
| :---: | :---: |
| ![NordArch Ändringshetta och dolda Git-kopplingar](docs/assets/screenshot-heat.png) | ![NordArch Riskradar](docs/assets/screenshot-hotspots.png) |
| Visar klossar som ändras oftast och dolda samändringar i Git utan direkt kodpil. | Rankar aktiva klossar efter ändringshetta, sprängradie, storlek, testluckor och fynd. |

---

## Kom igång

### Alternativ 1 — Windows-installer eller portabel ZIP (ingen Rust krävs)
Ladda ner senaste versionen (`1.0.0`) från **GitHub Releases**:
- **`NordArch-Setup-1.0.0-x64.exe`** — Vanligt installationsprogram (svenska/engelska, valfri mapp, Startmeny-genväg, valfri `PATH` och avinstallation).
- **`NordArch-1.0.0-win-x64-portable.zip`** — Fristående portabelt paket med `install-portable.ps1` och `uninstall-portable.ps1`.
- **`SHA256SUMS.txt`** — Kontrollsummor för filerna.

### Alternativ 2 — Bygg från källkod
Kräver [Rust](https://www.rust-lang.org/) (inga C-kompilatorer, ingen Node.js):

```powershell
cargo install --path .
```

Det installerar två program:
- **`nordarch`** — Kommandoradsverktyg (Agent-CLI) och lokal webbserver.
- **`nordarch-app`** — Terminalfri fönsterstartare för Windows.

### Öppna gränssnittet
- **Utan terminal:** Dubbelklicka på `nordarch-app.exe` (eller kör `scripts/install.ps1 -CreateShortcut` för att skapa en Startmeny-genväg på Windows).
- **Via terminal:** Kör `nordarch ui` i valfri projektmapp (öppnas automatiskt i skrivskyddat förhandsvisningsläge om `docs/arch.json` saknas).

---

## AI-agentarbetsflöde (Hooks & Handover)

Ge AI-agenter exakt överblick på millisekunder samtidigt som de hålls innanför projektets regler:

1. **1-kommandos inkoppling:** Kör `nordarch setup --write` i projektet för att skapa `docs/arch.json`, `AGENTS.md`-regler och en stopp-hook.
2. **Kvalitetshook / CI-gate:** Kör arkitektur- och kontraktskontroll automatiskt före commit eller leverans:
   ```powershell
   nordarch check --strict
   nordarch review --base main --strict
   ```
3. **Kort AI-minne (Handover + Lärdomar):** Håll en kort 10-sekunders `docs/HANDOVER.md` för nuläge mellan sessioner och låt AI-agenter föreslå kloss-lärdomar via Morgonfacket (`nordarch proposal add learning <kloss> --rule "..."`) — sparas som vanlig Markdown i `docs/learnings/` och följer automatiskt med i `nordarch brief <kloss>`.

Se [docs/AGENT_SETUP.md](docs/AGENT_SETUP.md) för färdiga mallar för `AGENTS.md`, hooks (PowerShell & POSIX/Git) och handover på både svenska och engelska.

---

## Vanliga CLI-kommandon

```powershell
nordarch check --strict      # Kontrollera regler, zoner och förbjudna beroenden
nordarch overview            # Kort överblick över projektets zoner och klossar
nordarch brief <kloss|fil>   # 1-anrops kompakt sammanfattning för AI-agenter
nordarch focus <kloss>       # Detaljer och beroenden för en specifik byggkloss
nordarch impact <kloss>      # Visa vad som påverkas vid ändringar i en kloss
nordarch path <från> <till>  # Visa beroendeväg mellan två byggklossar
nordarch why <från> <till>   # Förklara exakta filer och symboler bakom en pil
nordarch review --base main  # Leverans- & kontraktsvakt mot Git-baslinje
nordarch hotspots            # Riskradar som rankar var nästa insats gör störst nytta
nordarch cleanup             # Lista troligen oanvända filer/symboler och utgående klossar
nordarch heat                # Visa ändringshetta & dolda Git-kopplingar (30/90 dagar)
nordarch exclude add <glob>  # Undanta tredjeparts- eller genererad sökväg i arch.json
nordarch diff                # Jämför nuvarande arkitektur mot Git-baslinje
nordarch trend               # Visa arkitekturens hälsotrend över tid
```

### Undanta tredjeparts- och genererad kod

För att hoppa över importerade tredjepartsbibliotek eller genererade mappar (så de inte ger falska fel för radgräns, cirklar, drift, städkoll eller hetta, samtidigt som övriga mappar fortfarande bevakas automatiskt), lägg till `exclude_paths` under `meta` i `docs/arch.json`:

```json
{
  "meta": {
    "roots": ["src"],
    "exclude_paths": ["src/ThirdParty/**", "vendor/**"]
  }
}
```

> **Obs:** `exclude_paths` är primärt avsett för importerad tredjepartskod eller genererade filer. Utvecklare och AI-agenter får **aldrig** använda det för att dölja cirklar, radgränsbrott eller andra arkitekturproblem i projektets egen kod.

Du kan även hantera undantag direkt i gränssnittet (**Undantagna sökvägar** i Översikt, eller 1-klicks **Undanta mapp** / **Undanta fil** i Inkorgen) eller via `nordarch exclude add|remove <glob>`.

---

## Filstruktur & ägarskap

NordArch separerar medvetet avsikt, layout och genererad cache i fyra tydliga filer:

| Fil | Versioneras i Git? | Syfte |
| :--- | :--- | :--- |
| `docs/arch.json` | Ja | Enda sanningen för zoner, regler, byggklossar, flöden och kantfall. |
| `docs/arch.layout.json` | Valfritt | Kvarterspositioner, vikta grupper och valt tema. Kan raderas utan dataförlust. |
| `.nordarch/observed.json` | Nej (git-ignorerad) | Kodskannerns snabba cache (byggs om automatiskt på millisekunder). |
| `.nordarch/proposals/*.json` | Nej (git-ignorerad) | Förslag från AI-agenter som godkänns i gränssnittets Morgonfack. |

Mer teknisk dokumentation finns i [docs/ARKITEKTUR.md](docs/ARKITEKTUR.md).

---

## Utveckling & verifiering

```powershell
# Kontrollera kodkvalitet utan varningar
cargo clippy --all-targets -- -D warnings

# Kör alla tester
cargo test

# Kontrollera NordArchs egen arkitektur
cargo run -- check --strict
```

---

## Licens

Projektet är licensierat under **Functional Source License, Version 1.1, MIT Future License (`FSL-1.1-MIT`)** — se [LICENSE](LICENSE) för fullständiga villkor.

- **Gratis för eget bruk:** Du får använda, ändra och köra NordArch fritt i eget arbete (även inom företag), utbildning och forskning.
- **Inga konkurrerande produkter:** Du får inte paketera, sälja eller erbjuda NordArch som en konkurrerande kommersiell produkt eller tjänst utan kommersiell licens. Kontakta rättighetsinnehavaren för kommersiell licensiering.
- **Blir MIT efter 2 år:** Varje släppt version övergår automatiskt till **MIT**-licens två år efter utgivningsdatumet.
- **Varumärke:** Namnet **NordArch** och tillhörande logotyper tillhör rättighetsinnehavaren och får inte användas för att marknadsföra konkurrerande produkter.

Samtliga tredjepartsberoenden använder enbart tillåtna öppna licenser (MIT, Apache-2.0, BSD, ISC, Unlicense/CC0) och finns dokumenterade i [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
