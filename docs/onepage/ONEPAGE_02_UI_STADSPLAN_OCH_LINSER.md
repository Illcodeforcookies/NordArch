# ONE-PAGE 02: Fast Stadsplan, 4 Linser & Sidopanel (Människo-UI)
**Projekt:** NordArch (Fas 1) | **Datum:** 2026-12-17 | **Mål:** 10-sekundersblick utan hårboll (20 → 500 filer)

---

## 1. Skärmritning med utpekningar *(Nivå 2 — Fast Stadsplan på `NorthImprove`)*

```text
┌───────────────────────────────────────────────────────────────────────────────────────────────────┐
│ [1] NORDARCH · NorthImprove   (Karta) | Flöden | Kantfall | Byggklossar    [2] [Ctrl+K Sök...]    │
│     Zoom: [System · 4] [● Stadsplan · 18]   [3] [✓ Bara problem (2)] [✓ Dölj omvägar] [📥 Drift 1]│
├────────────────────────────────────────────────────────────────────┬──────────────────────────────┤
│                                                                    │ [7] SIDOPANEL · KLOSSKORT    │
│   ┌────────────── [4] GRÄNSSNITT (Lager 2 · fast kvarter) ──────┐  │ ──────────────────────────── │
│   │  ┌─────────────┐   ┌──────────────┐   ┌──────────────────┐  │  │  Sandlådelivscykel (runner)  │
│   │  │ Kommandoskal│   │Morgonöversikt│   │ Dashboard        │  │  │  Zon: Sandlåda · Aktiv       │
│   │  │ 4 f · 🟢  [M]│   │ 1 f · 540/600│   │ 2 f · 🟢      [M]│  │  │  Taggar: [io] [git] [shell]  │
│   │  └─────────────┘   └──────────────┘   └──────────────────┘  │  │                              │
│   └────────────────────────────┬────────────────────────────────┘  │  Filer (1):                  │
│                                │ (klumpad huvudväg · 6 pilar)      │   • runner.py   558/600 🟡   │
│   ┌── SANDLÅDA (Lager 1) ──────┴──┐  ┌── ANALYS & GRINDAR ──────┐  │  Fasad: runner.py 🔒         │
│   │ ┌───────────────┐ ┌─────────┐ │  │ ┌──────────┐ ┌─────────┐ │  │  Byggkloss-symboler (3):     │
│   │ │Sandlådelivsc. │ │Git-motor│ │  │ │Grindar 🔒│ │Röntgen  │ │  │   start_experiment_sandbox…  │
│   │ │558/600 🟡  [M]│ │2 f · 🟢 │ │  │ │[pure] 🟢 │ │1 f · 🟢 │ │  │  Kantfall: 2 gröna · 1 RÖD!  │
│   │ └───────────────┘ └─────────┘ │  │ └──────────┘ └─────────┘ │  │                              │
│   │ ┌───────────────┐ ┌╌╌╌╌╌╌╌╌╌┐ │  │ ┌──────────┐ ┌─────────┐ │  │  ── [8] 4 SNABBKNAPPAR ──    │
│   │ │Kommandokörare │ ┆+ny fil? ┆ │  │ │Minne     │ │Resultat │ │  │  [+ Ny planerad kloss]       │
│   │ │1 f · 🟢    [M]│ ┆ 🟡 NY   ┆ │  │ │1 f · 🟢  │ │1 f · 🟢 │ │  │  [+ Lägg till kantfall]      │
│   │ └───────────────┘ └╌╌╌╌╌╌╌╌╌┘ │  │ └──────────┘ └─────────┘ │  │  [✓ Godkänn / ✕ Avslå drift] │
│   └────────────────┬──────────────┘  └─────────────┬────────────┘  │  [📋 Kopiera AI-uppdrag]     │
│                    ▼ [5] port-märken (0 linjespagetti!)            │                              │
│   ═══════════════════════════════════════════════════════════════  │  ── 1-HOPPS EGO-LÄGE ──      │
│   [6] GRUNDPLATTA:  [Kontrakt/Model · 17 in] [Lagring · 6] [Spår]  │  Anropas av: cli_sandbox     │
│                     (Klick/hovring tänder exakt de 17 pilarna!)    │  Pratar med: gates, git_ops  │
└────────────────────────────────────────────────────────────────────┴──────────────────────────────┘
```

### Utpekningar (1–8)
1. **Linsväxlare (1 lins i taget, aldrig rörig soppa):** *Karta* · *Flödespartitur* · *Kantfall* · *Byggklossar*.
2. **Sök-strålkastare (`Ctrl+K`):** Träffar domän, kloss, symbol, fil eller kantfall på < 16 ms → lyser upp träffen + 1-hoppsgrannar och dimmar resten till 15 %.
3. **Snabbfilter i 1 klick:**
   - **Bara problem:** Döljer allt grönt — visar bara röda regelbrott, filer nära/över 600 rader och röda kantfallsluckor.
   - **Dölj omvägar (på som standard):** Transitiv reduktion rensar bort **41 %** överflödiga pilar i `NorthImprove`.
   - **Drift-inkorg (`📥`):** Öppnar morgonens gula förslag (nya okända filer eller AI-förslag från worktrees).
4. **Låsta Kvarter + 2D-rutnät:** Du drar *bara* de 5–10 kvarteren (sparas i `docs/arch.layout.json`). Klossarna inuti packas snyggt i 2D (3×3 etc.) så även 20 moduler får plats på 1 skärm. Nya klossar landar i nästa lediga ruta i sitt kvarter — inget annat kvarter flyttar sig 1 pixel.
5. **Port-märken i stället för 17 korsande streck:** Små brickor som `[M]` visar att en kloss använder Grundplattan utan att rita en linjegardin.
6. **Grundplatta (Foundation Bus):** Delade nav (zon `display: "bus"` eller ≥ 6 in-pilar) ligger lugnt i botten; klicka eller hovra för att tända alla dess pilar i 1-hoppsläge.
7. **Nivå 3 — Klosskort i sidopanel:** Visar alla bakomliggande filer med radantal (`558/600`), låst fasad, officiella symboler, kantfallsstatus och 1-hopps anropare/beroenden.
8. **De 4 validerade snabbknapparna (INGEN frihandspil-ritning på kartan!):** Varje klick skickar en liten atomisk patch via `nordarch` (exakt samma motor som AI-CLI:t) eller skapar ett färdigt, token-snålt AI-uppdrag till urklipp.

---

## 2. De 3 semantiska zoomnivåerna *(innehållet byts, inte bara skalan)*

| Zoomnivå | När den visas | Max synliga rutor | Vad ögat ser på 3 sekunder |
| :--- | :--- | :--- | :--- |
| **Nivå 1 — Systemvy** | Standard i stora projekt (> 40 klossar) | **4–10 kvarter** | Zoner per lager, klumpade pilar med siffra (`Sandlåda → Grundplatta · 14`), grön/gul/röd zonhälsa. |
| **Nivå 2 — Fast Stadsplan** | Standard i små/medelstora projekt, eller vid klick in i 1–2 kvarter | **8–25 byggklossar** | 2D-rutnät i kvarter, grannzoner som små gränsportar, statusikoner (`🟡 558/600`, `🔴 brott`), Grundplatta. |
| **Nivå 3 — Klosskort & Filer** | Klick på kloss eller `Ctrl+K`-träff | **1 kloss + 1-hoppsgrannar** | Alla filer i klossen, radmätare, fasad, symboler, kantfall och de 4 snabbknapparna i sidopanelen. |

---

## 3. De övriga 3 fokuserade One-Page-linserna *(rena HTML/CSS-vyer)*

| Lins | Visuell form | Vad den löser på 5 sekunder |
| :--- | :--- | :--- |
| **Flödespartitur** | Horisontella tidsstaplar per steg mot en vertikal röd budgetlinje (`budget_ms`) | Ser direkt vilket steg som äter budgeten och vilka klossar som är inblandade. |
| **Kantfallsmatris** | 2D-rutnät (`rader × kolumner`) med trafikljus: 🟢 `expect + test` · 🟡 `saknar test` · 🔴 `tom lucka` | Klick i tom röd cell → snabbknapp `+ Lägg till kantfall` eller `Kopiera AI-uppdrag`. |
| **Byggkloss-katalog** | Blixtsnabb sökbar tabell (`Förmåga · Ägarkloss · Fasad · Symboler · Status`) | Produktägarens och AI:ns gemensamma register mot dubbelkod. |

---

## 4. Så fungerar 1-klicksknappen `[📋 Kopiera AI-uppdrag]`

När du markerar 1–3 klossar (eller ett rött fel / en gul lucka) och skriver 1 rad avsikt kopierar NordArch ett **kirurgiskt, token-snålt uppdrag (~120 tokens)** till urklipp:
```text
UPPDRAG (NordArch): Bryt ut utvärderingssteget ur runner.py innan 600-raderstaket.
MÅLKLOSS: runner (zon: sandbox, fasad: src/northimprove/runner.py, max 600 rader)
REGLER: Behåll fasaden runner.py; ny privat hjälpfil ska matcha src/northimprove/runner*.py.
FÖRBJUDET: Inga cirklar; får EJ anropa interface.
KONTROLL: Kör `nordarch focus runner` före ändring och `nordarch check --strict` efteråt.
```
