#!/usr/bin/env bash
set -uo pipefail

FORMAT="claude"
if [ "${1:-}" = "--format" ] && [ -n "${2:-}" ]; then
  FORMAT="$2"
fi
PLUGIN_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

INPUT="$(cat 2>/dev/null || true)"
if [ "$FORMAT" = "copilot" ]; then
  HOOK_CWD="$(printf '%s' "$INPUT" | jq -r '.cwd // empty' 2>/dev/null || true)"
  case "$HOOK_CWD" in
    /*) [ -d "$HOOK_CWD" ] && cd "$HOOK_CWD" 2>/dev/null ;;
  esac
fi

emit() {
  if [ "$FORMAT" = "copilot" ]; then
    jq -cn --arg context "$1" '{additionalContext: $context}'
  else
    jq -cn --arg context "$1" '{
      hookSpecificOutput: {
        hookEventName: "SessionStart",
        additionalContext: $context
      }
    }'
  fi
}

SETUP_MSG="$("$PLUGIN_DIR/hooks/refresh-setup.sh" | tr '\n' ' ' | sed 's/ *$//')"

DOLT_MSG="$("$PLUGIN_DIR/hooks/install-dolt.sh" | tr '\n' ' ' | sed 's/ *$//')"

PLUGIN_VERSION="$(jq -r '.version // empty' "$PLUGIN_DIR/.claude-plugin/plugin.json" 2>/dev/null)"
PLUGIN_VERSION_ARGS=()

REQUIRED="$(tr -d '[:space:]' <"$PLUGIN_DIR/tsk-version")"

TSK_INSTALL_MSG="$("$PLUGIN_DIR/hooks/install-tsk.sh" | tr '\n' ' ' | sed 's/ *$//')"
for bin_dir in "${TSK_INSTALL_DIR:-}" "${TSK_HOMEBREW_BIN_DIR:-/opt/homebrew/bin}" /usr/local/bin "${HOME:-/nonexistent}/.local/bin"; do
  [ -n "$bin_dir" ] && [ -x "$bin_dir/tsk" ] || continue
  case ":${PATH:-}:" in *":$bin_dir:"*) ;; *) PATH="$bin_dir:${PATH:-}" ;; esac
done

installed_version() {
  command -v tsk >/dev/null 2>&1 && tsk --version 2>/dev/null | grep -Eo '[0-9]+\.[0-9]+\.[0-9]+' | head -n 1
}

installed_is_current() {
  local installed
  installed="$(installed_version)"
  [ -n "$installed" ] &&
    [ "$(printf '%s\n%s\n' "$REQUIRED" "$installed" | sort -t. -k1,1n -k2,2n -k3,3n | head -n 1)" = "$REQUIRED" ]
}

if ! installed_is_current; then
  emit "tsk $REQUIRED or later is required and could not be installed automatically. Run \`plugin/hooks/install-tsk.sh\` from the plugin directory or \`tsk self-update\`, then run \`tsk thread session-start </dev/null\` (or restart the session) to complete session start. $SETUP_MSG $TSK_INSTALL_MSG $DOLT_MSG"
  exit 0
fi

if [ -n "$PLUGIN_VERSION" ] &&
  tsk thread session-start --help 2>/dev/null | grep -q -- '--plugin-version'; then
  PLUGIN_VERSION_ARGS=(--plugin-version "$PLUGIN_VERSION")
fi

if [ -z "$SETUP_MSG$DOLT_MSG$TSK_INSTALL_MSG" ] && [ "$FORMAT" != "copilot" ]; then
  exec tsk thread session-start ${PLUGIN_VERSION_ARGS[@]+"${PLUGIN_VERSION_ARGS[@]}"} <<<"$INPUT"
fi

TSK_FORMAT_ARGS=()
[ "$FORMAT" = "copilot" ] && TSK_FORMAT_ARGS=(--format copilot)
TSK_OUTPUT="$(tsk thread session-start ${TSK_FORMAT_ARGS[@]+"${TSK_FORMAT_ARGS[@]}"} ${PLUGIN_VERSION_ARGS[@]+"${PLUGIN_VERSION_ARGS[@]}"} <<<"$INPUT")"
if [ -z "$TSK_OUTPUT" ]; then
  REST="$(printf '%s %s %s' "$SETUP_MSG" "$TSK_INSTALL_MSG" "$DOLT_MSG" | sed 's/^ *//; s/ *$//')"
  [ -n "$REST" ] && emit "$REST"
  exit 0
fi
TSK_MSG="$(printf '%s' "$TSK_OUTPUT" | jq -r '.additionalContext // .hookSpecificOutput.additionalContext // empty' 2>/dev/null)"
emit "$(printf '%s %s %s %s' "$TSK_MSG" "$SETUP_MSG" "$TSK_INSTALL_MSG" "$DOLT_MSG" | sed 's/^ *//; s/ *$//')"
