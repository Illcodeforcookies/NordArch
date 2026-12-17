# NorthImprove + NordArch — Löskopplad svitkoppling

> **Noll kodberoende:** `NorthImprove` (`D:\Projects\NorthImprove`) och `NordArch` (`D:\Projects\NordArch`) importerar **aldrig** varandra i kod. Hela svitsamarbetet går genom det öppna filkontraktet `docs/arch.json`, `.nordarch/proposals/*.json` samt CLI-binären `nordarch.exe`.

---

## 1. Filkontrakt (4 skrivägare, 0 krockar i worktrees)
- **`docs/arch.json`**: Versioneras i Git. Definierar zoner (`foundation`, `analysis`, `sandbox`, `interface`), sidovärldsregler (`forbid_tag_deps`), byggklossar, `flows` och kantfallsmatriser (`matrices`).
- **`docs/arch.layout.json`**: Valfri layout- och tema-fil (7 inbyggda teman med `dark` / Obsidian Charcoal som standard, inkl. `nordic_pine`, `nordic_slate`, `nordic_blueprint`, `default`, `high_contrast`, `colorblind`) — läses aldrig av AI-agenter (0 tokens).
- **`.nordarch/observed.json`**: Git-ignorerad lokal kodskanner-cache (`< 50 ms`).
- **`.nordarch/proposals/<id>.json`**: AI-agenter i sandlåda/worktree föreslår nya klossar, driftmappning, dubblettundantag, kantfall eller kloss-lärdomar (`docs/learnings/<kloss>.md`) via `nordarch proposal add` utan att mutera `docs/arch.json` under parallella experiment.

---

## 2. Standardflöde i en `NorthImprove`-körning

### A. Engångsstart i ett projekt
```powershell
nordarch init --write --lang sv --project NorthImprove
nordarch check --strict --json
```

### B. Före experiment eller refaktorering (AI i worktree, < 50 ms)
```powershell
nordarch overview --lang sv
nordarch brief gates --lang sv
nordarch path gates runner
```

### C. När ny fil skapas i sandlådan (utan att röra `docs/arch.json`)
```powershell
nordarch proposal add --id prop_eval_1 --path src/northimprove/eval_new.py --block gates --author worktree-1 --reason "Ny utvärderingsmodul" --json
```

### D. Avslutande experimentgrind före merge till `main`
```powershell
nordarch check --strict --json
nordarch diff --base main --strict --json
nordarch trend --limit 6 --lang sv
nordarch flow conclude_exp --lang sv
nordarch matrix --gaps --lang sv
```
- `check --strict` och `diff --base main --strict` returnerar exit-kod `1` om ett nytt rött regelbrott (cirkel, `forbid_tag_deps`, zonbrott, fasadbrott eller omapad driftfil) införts jämfört med `main`.

### E. Mänsklig visuell granskning
```powershell
nordarch ui --base main
```
Öppnar Fast Stadsplan med aktivt **Git-spöklager** mot `main`, plus de tre kompletterande One-Page-linserna (**Flöden**, **Kantfall**, **Byggklossar**) och morgonens Drift-inkorg för 1-klicksgodkännande av `.nordarch/proposals/*.json`.
