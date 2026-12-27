# 01 — Project, Privacy & Safety Rules

- **Plain communication:** Reply concisely without unnecessary jargon. State facts, trade-offs, and verification evidence clearly.
- **Portable workspace & caches:** Derive paths dynamically from the repository root (`$PSScriptRoot` or relative paths). Respect the team's configured cache directories and never scatter stray project files outside the workspace.
- **Read-only reference folders:** Treat external reference code, specs, and standards directories as strictly read-only. Never modify them, copy copyrighted text into the repository, or commit them to Git.
- **Secrets & customer data:** Never place real customer names, personal data (PII), API keys, tokens, private keys (`.env`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `credentials.json`), local test fixtures, or real production coordinates/records in source code, tests, commit messages, screenshots, or reports.
- **Git hygiene:** Never force-push, skip hooks (`--no-verify`), or push directly to protected branches (`main`/`master`). Use feature or release-upload branches.
- **Anonymized local debugging (read-only):** When a bug in real data is impossible to diagnose from screenshots alone, ask for the local path and inspect it **strictly read-only**, converting measurements to relative/anonymized values. Never copy real input files into the repo or print identifying names, paths, or raw records in code, tests, commits, or reports.
