#!/usr/bin/env bash
set -uo pipefail

INPUT="$(cat 2>/dev/null || true)"

command -v tsk >/dev/null 2>&1 || exit 0

HOOK_CWD="$(printf '%s' "$INPUT" | jq -r '.cwd // empty' 2>/dev/null || true)"
case "$HOOK_CWD" in
  /*) [ -d "$HOOK_CWD" ] && cd "$HOOK_CWD" 2>/dev/null ;;
esac

printf '%s' "$INPUT" | tsk session end >/dev/null 2>&1 || true

STATUS="$(tsk ledger status --local 2>/dev/null)" || exit 0
case "$STATUS" in
  *"not pushed"*) ;;
  *) exit 0 ;;
esac

tsk ledger push --background "End of session" >/dev/null 2>&1 || true
exit 0
