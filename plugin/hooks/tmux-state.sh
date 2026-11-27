#!/usr/bin/env bash
set -uo pipefail

cat >/dev/null 2>&1 || true
[ -n "${TMUX_PANE:-}" ] || exit 0
command -v tsk >/dev/null 2>&1 || exit 0
tsk tmux state "${1:-none}" >/dev/null 2>&1 || true
exit 0
