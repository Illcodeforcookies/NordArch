# NordArch

*Read this in [English](README.md).*

**Lokalt, deterministiskt arkitekturverktyg som ger en tydlig överblickskarta över kodprojekt för människor och snabba, exakta svar för AI-agenter — utifrån en enda gemensam sanning.**

NordArch läser din kodbas lokalt och jämför verkligheten mot en enkel, maskinläsbar arkitekturfil (`docs/arch.json`). Resultatet presenteras både i ett rent, byggfritt fönstergränssnitt för människor och via ett blixtsnabbt kommandoradsverktyg (CLI) för AI-agenter och CI.

---

## Varför NordArch?

- **En enda sanning (`docs/arch.json`):** Zoner, tillåtna beroenden, sidovärldsregler, flödesbudgetar, byggklossar och kantfall definieras på ett enda ställe.
- **Två gränssnitt mot samma karta:**
  - **Människo-UI (`nordarch-app` / `nordarch ui`):** En 10-sekunders One-Page-överblick utan hårboll, byggd i ren HTML5 Canvas utan Node.js eller Electron.
  - **Agent-CLI (`nordarch`):** Deterministiska, token-snåla svar på millisekunder så att AI-agenter hittar rätt byggklossar och håller sig inom arkitekturens regler.
- **100 % lokalt och skrivskyddat som standard:** Förhandsvisa vilken kodmapp som helst med ett klick utan att en enda fil skapas eller ändras i projektet.

---

## Huvudfunktioner

- **4 interaktiva linser:** Växla direkt mellan **Karta**, **Flöden**, **Kantfall** och **Byggklossar**.
- **Flera programmeringsspråk:** Exakt AST-analys i ren Rust för **Rust**, **TypeScript/JavaScript**, **Python** och **C#**.
- **Mapputforskare & 1-klicks förhandsvisning:** Bläddra mellan lokala projekt och öppna valfri kodmapp i skrivskyddat förhandsvisningsläge — även om projektet saknar `docs/arch.json`.
- **Git-historik & hälsotrend:** Jämför arkitekturen mot tidigare commits (`diff`), visa förändringar som spöklager i kartan och följ hälsotrenden över tid (`trend`).
- **Morgonfack (Inkorg):** Parallella AI-agenter kan lämna förslag i `.nordarch/proposals/` som du granskar och godkänner med ett klick i gränssnittet.
- **Teman & export:** 7 inbyggda färgteman (inklusive *Obsidian Charcoal*, *Nordic Paper*, *Högkontrast* och *Färgblind*) samt 1-klicks export till **PNG** och **SVG**.

---

## Kom igång

### 1. Bygg och installera från källkod
Kräver [Rust](https://www.rust-lang.org/) (inga C-kompilatorer, ingen Node.js).

```powershell
cargo install --path .
```

Det installerar två program:
- **`nordarch`** — Kommandoradsverktyg (Agent-CLI) och lokal webbserver.
- **`nordarch-app`** — Terminalfri fönsterstartare för Windows.

### 2. Öppna gränssnittet
- **Utan terminal:** Dubbelklicka på `nordarch-app.exe` (eller kör `scripts/install.ps1 -CreateShortcut` för att skapa en Startmeny-genväg på Windows).
- **Via terminal:** Kör i valfri projektmapp:
  ```powershell
  nordarch ui
  ```
  Om projektet saknar `docs/arch.json` öppnas det automatiskt i skrivskyddat förhandsvisningsläge.

### 3. Spara en arkitekturkarta i ett projekt
För att generera en startkarta (`docs/arch.json`) och spara den i ditt projekt:

```powershell
nordarch setup --write
```

---

## Vanliga CLI-kommandon

```powershell
nordarch check --strict   # Kontrollera regler, zoner och förbjudna beroenden
nordarch overview         # Kort överblick över projektets zoner och klossar
nordarch brief            # Kompakt sammanfattning för AI-agenter
nordarch focus <kloss>    # Detaljer och beroenden för en specifik byggkloss
nordarch impact <kloss>   # Visa vad som påverkas vid ändringar i en kloss
nordarch path <från> <till> # Visa beroendeväg mellan två byggklossar
nordarch diff             # Jämför nuvarande arkitektur mot Git-baslinje
nordarch trend            # Visa arkitekturens hälsotrend över tid
```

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

Projektet är licensierat under **MIT**. Samtliga tredjepartsberoenden använder enbart tillåtna öppna licenser (MIT, Apache-2.0, BSD, ISC, Unlicense/CC0) och finns dokumenterade i [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
