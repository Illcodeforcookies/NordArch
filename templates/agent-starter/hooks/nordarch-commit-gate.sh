#!/usr/bin/env sh
# Fail-closed Git pre-commit gate powered by NordArch.
# Copy to .git/hooks/pre-commit and run: chmod +x .git/hooks/pre-commit

set -eu

BASE_BRANCH="${NORDARCH_BASE_BRANCH:-main}"

if ! command -v nordarch >/dev/null 2>&1; then
  if [ "${ALLOW_MISSING_NORDARCH:-0}" = "1" ]; then
    echo "WARN: nordarch not found in PATH (bypassed via ALLOW_MISSING_NORDARCH=1)." >&2
    exit 0
  fi
  echo "FAIL-CLOSED: 'nordarch' is missing from PATH. Install nordarch or set ALLOW_MISSING_NORDARCH=1." >&2
  exit 1
fi

nordarch check --strict
nordarch diff --base "$BASE_BRANCH" --strict
nordarch review --base "$BASE_BRANCH" --strict
