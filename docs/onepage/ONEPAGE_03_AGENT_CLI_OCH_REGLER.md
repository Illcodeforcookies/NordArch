# ONE-PAGE 03: Regelmotor, Trafikljusmatris & Agent-CLI
**Projekt:** NordArch (Fas 1) | **Datum:** 2026-12-17 | **Mål:** 0 fasta AI-tokens, < 50 ms CLI, 0 falska grönflaggor

---

## 1. Top-Down Trafikljusmatris *(Vad händer vid varje kodhändelse?)*

| Kodhändelse (analyserad på exakt filnivå) | `nordarch check` *(natt/worktree)* | `nordarch check --strict` *(hook/merge)* | Effekt för AI & Produktägare |
| :--- | :---: | :---: | :--- |
| **Privat hjälpfil i godkänd kloss** *(t.ex. `runner_eval.py` matchar `runner*.py`, anropas bara av `runner.py`)* | 🟢 **GRÖN** (exit 0) | 🟢 **GRÖN** (exit 0) | Nattkörning rullar vidare utan stopp vid 600-raderssplitt. |
| **Helt ny okänd fil utanför alla klossar** *(inga regelbrott i övrigt)* | 🟡 **GUL** (exit 0) | 🔴 **RÖD** (exit 1) | Hamnar i morgonens Gula Drift-inkorg; måste godkännas/mappas före merge. |
| **Fil närmar sig taket** *(90–100 % av `max_file_lines`, t.ex. 540–600 rader)* | 🟡 **GUL** (exit 0) | 🟡 **GUL** (exit 0) | Tidig varning på klossen i UI & `focus` innan gränsen spräcks. |
| **Fil över taket** *(> 600 rader)* | 🔴 **RÖD** (exit 1) | 🔴 **RÖD** (exit 1) | Omedelbart stopp (bryt ut modul). |
| **Cirkelberoende på filnivå** *(direkt eller indirekt, inkl. via re-export)* | 🔴 **RÖD** (exit 1) | 🔴 **RÖD** (exit 1) | Omedelbart stopp. Exakt filkedja skrivs ut (`A → B → A`). |
| **Förbjuden zonkontakt** *(t.ex. `analysis → interface`)* | 🔴 **RÖD** (exit 1) | 🔴 **RÖD** (exit 1) | Omedelbart stopp. Visar vilken zonregel som bröts. |
| **Sidovärldsbrott** *(`forbid_tag_deps`, t.ex. `gates [pure] → storage [io]`)* | 🔴 **RÖD** (exit 1) | 🔴 **RÖD** (exit 1) | Omedelbart stopp. Hindrar disk/Git/skal-läckage i ren logik. |
| **Fasadbrott** *(annan zon importerar privatfil i stället för klossens `facade`)* | 🔴 **RÖD** (exit 1) | 🔴 **RÖD** (exit 1) | Omedelbart stopp. Pekar ut officiella fasaden att importera. |
| **Saknad officiell symbol** *(listad i `blocks[].symbols`, borta i kod)* | 🟡 **GUL** (exit 0) | 🔴 **RÖD** (exit 1) | Stoppar tyst omdöpning/radering av officiell byggkloss. |
| **Import i `#[cfg(test)]` eller ren testfil (`tests/*`)** | ⚪ **IGNORERAD** | ⚪ **IGNORERAD** | 0 falska cirklar från testkod i `NordPillar` och `NorthImprove`. |

---

## 2. Agent-CLI: 8 kirurgiska läskommandon + 4 atomiska patch-kommandon

**Regel:** Rent CLI (`nordarch ...`) = **0 fasta tokens** i systemprompten. Standardutdata är kompakt radtext med hårt `--max-tokens` (standard `220`; `--json` finns för skript). Kapas svaret syns 1 rad: `... (+9 more; narrow with --zone or --depth 1)`.

### Läskommandon (AI + hooks + tester)

| Kommando | Tokenbudget | Exempel på kompakt utdata *(på riktiga `NorthImprove`)* | Fas |
| :--- | :---: | :--- | :---: |
| **`nordarch check [--strict]`** | **~15 t** *(grön)* | `OK 23 files · 18 blocks · 0 red · 1 yellow (runner.py 558/600)` | **Fas 1** |
| **`nordarch overview`** | **~100–180 t** | `ZONES: L0 foundation(3,bus) · L1 analysis(7) · L1 sandbox(4) · L2 interface(4)` + drift-rad | **Fas 1** |
| **`nordarch find <ord>`** | **~60–140 t** | `MATCH "secret": block=model(validation.py) sym=is_secret_filename,find_secret_content_hits` | **Fas 1** |
| **`nordarch focus <kloss\|fil>`** | **~120–220 t** | Kort om kloss, filer+rader, fasad, taggar, 1-hopps anropare/beroenden, symboler, kantfall | **Fas 1** |
| **`nordarch impact <kloss\|fil>`** | **~80–200 t** | `IMPACT gates (depth 2): direct=[runner,cli,cli_sandbox] · indirect=[__main__] · flows=[conclude_exp]` | **Fas 1** |
| **`nordarch path <A> <B>`** | **~50–100 t** | `DENY gates → storage: forbid_tag_deps (pure → io). Allowed via: runner` | **Fas 1** |
| **`nordarch flow <id>`** | **~90–180 t** | Steg-för-steg-partitur med `budget_ms` per kloss | Fas 2 |
| **`nordarch matrix [id\|kloss] [--gaps]`** | **~90–220 t** | Relevanta kantfall eller enbart röda/gula luckor | Fas 2 |

### Atomiska skrivkommandon *(delas 1:1 mellan UI:ts 4 snabbknappar och CLI — skrivs via `tmp` + rename + fillås)*
- `nordarch block add --id <id> --zone <z> --summary "..." [--status planned]` *(Fas 2)*
- `nordarch matrix set <matrix> <r:c> --expect "..." --owner <kloss> [--test <fil>]` *(Fas 2)*
- `nordarch drift approve <fil> --block <kloss>` / `nordarch drift reject <fil>` *(Fas 2)*
- `nordarch proposal add ...` *(AI i worktree skriver bara till `.nordarch/proposals/<id>.json` — Fas 2)*

---

## 3. Tidsbudget-partitur *(hårda fartkrav på Windows, `D:\`)*

```text
  nordarch overview / focus / impact  [██                  ]    5–15 ms  │ Gräns: 50 ms
  nordarch check (NorthImprove, 23 f) [███                 ]    8–18 ms  │ Gräns: 50 ms
  nordarch check (NordPillar, 145 f)  [████████            ]   20–40 ms  │ Gräns: 50 ms
  nordarch ui → synlig NordPillar-vy  [████████████        ]  200–450 ms │ Gräns: 500 ms
  500-noders stadsplan (1 bildruta)   [████                ]    2–8 ms   │ Gräns: 16.6 ms (60 FPS)
```

*(Varje budget verifieras med faktiska körningar i Fas 1 Go/No-Go-provet — aldrig gissat.)*
