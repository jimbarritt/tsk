#!/usr/bin/env bash
set -uo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$REPO_ROOT"

if [ "$(git rev-parse --is-shallow-repository 2>/dev/null)" = "true" ]; then
  git fetch --unshallow origin >/dev/null 2>&1 || true
fi

INPUT="$(cat)"
SOURCE="$(printf '%s' "$INPUT" | jq -r '.source // empty')"

if [ "$SOURCE" = "startup" ]; then
  git stash push -u -m "session-start-autostash" >/dev/null 2>&1 || true
  git checkout main >/dev/null 2>&1 || true
  git pull origin main >/dev/null 2>&1 || true
  if git stash list 2>/dev/null | grep -q "session-start-autostash"; then
    git stash apply >/dev/null 2>&1 || true
  fi
fi

PLUGIN_MSG=""
PLUGINS_FILE="${CLAUDE_CONFIG_DIR:-${HOME:-/nonexistent}/.claude}/plugins/installed_plugins.json"
for plugin in tsk swe; do
  key="$plugin@jimbarritt-claude-plugins"
  if ! jq -e --arg k "$key" 'any(.plugins[$k][]?; .scope == "user")' "$PLUGINS_FILE" >/dev/null 2>&1; then
    PLUGIN_MSG="$PLUGIN_MSG WARNING: the $plugin plugin is not installed at user scope. Ask the person to install it: claude plugin marketplace add jimbarritt/claude-plugins && claude plugin install $key --scope user, then start a new session."
  fi
done

TSK_MSG=""
SETUP_MSG="$("$REPO_ROOT/plugin/hooks/refresh-setup.sh" | tr '\n' ' ')"
DOLT_MSG="$("$REPO_ROOT/plugin/hooks/install-dolt.sh" | tr '\n' ' ')"
TSK_INSTALL_MSG="$("$REPO_ROOT/plugin/hooks/install-tsk.sh" | tr '\n' ' ')"
for bin_dir in "${TSK_INSTALL_DIR:-}" "${TSK_HOMEBREW_BIN_DIR:-/opt/homebrew/bin}" /usr/local/bin "${HOME:-/nonexistent}/.local/bin"; do
  [ -n "$bin_dir" ] && [ -x "$bin_dir/tsk" ] || continue
  case ":${PATH:-}:" in *":$bin_dir:"*) ;; *) PATH="$bin_dir:${PATH:-}" ;; esac
done
if command -v tsk >/dev/null 2>&1; then
  TSK_OUTPUT="$(printf '%s' "$INPUT" | tsk thread session-start)"
  TSK_MSG="$(printf '%s' "$TSK_OUTPUT" | jq -r '.hookSpecificOutput.additionalContext // empty' 2>/dev/null)"
else
  TSK_MSG="WARNING: tsk is not installed. Run \`plugin/hooks/install-tsk.sh\`, then run \`tsk thread session-start </dev/null\`."
fi

CONTEXT="$(printf '%s %s' "$TSK_MSG" "$SETUP_MSG $TSK_INSTALL_MSG $PLUGIN_MSG $DOLT_MSG" | sed 's/^ *//; s/ *$//')"
if [ -n "$CONTEXT" ]; then
  jq -n --arg context "$CONTEXT" '{
    hookSpecificOutput: {
      hookEventName: "SessionStart",
      additionalContext: $context
    }
  }'
fi
