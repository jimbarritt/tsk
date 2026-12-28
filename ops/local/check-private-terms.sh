#!/usr/bin/env bash
set -u
export LC_ALL=C

usage() {
  cat <<'EOF'
check-private-terms.sh: block private setup details before they enter a public repo.

USAGE
  check-private-terms.sh                  check the added lines of the staged diff
  check-private-terms.sh <message-file>   check a commit message file
  check-private-terms.sh --range <range>  check the added lines and the commit messages
                                          of a revision range (git log syntax)
  check-private-terms.sh --stdin          check the lines of standard input
  check-private-terms.sh --help           print this text

WHAT IT CHECKS
  Generic patterns, which are in this script: token prefixes, private key headers, URLs
  with a user and a password, absolute home paths, email addresses, platform identifiers,
  and phrases that describe a network allow-list, a proxy or the location of a credential.
  A mission ID is reported unless it is in the test data scheme: M-EXAMPLE-... or
  M-XXX-EXAMPLE-...
  Commit message patterns, for a message file and the messages of a range only: a task
  ID, and a line that starts with Agent-Session:.
  Private terms, which are in a file outside the repo: one extended regular expression
  on each line, matched without regard to case. A blank line and a line that starts
  with # are ignored. The file is TSK_PRIVATE_TERMS, else
  ${XDG_CONFIG_HOME:-$HOME/.config}/tsk/private-terms.txt. With no such file, only the
  generic patterns run, and one line on standard error says so. The script never prints
  the file. A report names a private term by its line number in the file.

  The staged diff and a range are read with zero lines of context. Only added lines are
  checked, and the path of a new file. Binary files, Cargo.lock,
  ops/local/check-private-terms.sh and ops/local/check-private-terms-test.sh are never
  checked. In a message file, a line that starts with # and every line after the
  scissors line are ignored.

REPORT
  One line for each match, on standard output:
    <file>:<line>: <pattern name>: <matched text>
    message:<line>: <pattern name>: <matched text>
    <sha>:<file>:<line>: <pattern name>: <matched text>      (--range)
    <sha>:message:<line>: <pattern name>: <matched text>     (--range)
    stdin:<line>: <pattern name>: <matched text>             (--stdin)

EXIT STATUS
  0  no match, or TSK_PRIVACY_OVERRIDE=1 is set
  1  one match or more
  2  usage error

EXCEPTIONS
  A line that contains the marker privacy-ok is not checked. The count of such lines is
  printed on standard error.
  TSK_PRIVACY_OVERRIDE=1 prints the matches and exits 0:
    TSK_PRIVACY_OVERRIDE=1 git commit

ALLOWED FORMS
  Home paths:  /Users/a.b/  /Users/<name>/  /home/user/  /home/<user>/  /home/jane/
               /home/u/  /root/
  Email:       @users.noreply.github.com  @example.com  @example.org  @example.net
               @localhost  @invalid  the top-level domains test, invalid, example and
               localhost  a noreply address in a Co-Authored-By or Signed-off-by trailer
               git@<host>, the user of an SSH remote
  Identifiers: cse_01, session_01 or env_01 followed by one repeated letter and a digit,
               such as cse_01AAAAAAAAAAAAAAAAAAAAAAA1; a UUID whose second group is 0000
  Key header:  the header alone between quotes, such as "-----BEGIN PRIVATE KEY-----"
  URL:         a password that starts with $ or <, such as https://user:${TOKEN}@host

INSTALL AS HOOKS
  Run these commands from the root of the repo. They install a pre-commit hook and a
  commit-msg hook. An existing hook is renamed to <hook>.chained and runs after the
  check. A hook that already names this script is left as it is.

    hooks="$(git rev-parse --git-path hooks)"
    mkdir -p "$hooks"
    for h in pre-commit commit-msg; do
      f="$hooks/$h"
      if [ -e "$f" ] && grep -q check-private-terms "$f"; then continue; fi
      if [ -e "$f" ]; then mv "$f" "$f.chained"; fi
      printf '%s\n' '#!/usr/bin/env bash' \
        'check="$(git rev-parse --show-toplevel)/ops/local/check-private-terms.sh"' \
        'if [ -x "$check" ]; then "$check" "$@" || exit 1; fi' \
        'next="$0.chained"' \
        'if [ -x "$next" ]; then exec "$next" "$@"; fi' \
        'exit 0' > "$f"
      chmod +x "$f"
    done

  Git gives the pre-commit hook no argument, so it checks the staged diff. Git gives the
  commit-msg hook the path of the message file, so it checks the message. A tool that
  writes its own hook to the same path later replaces the chain: run the commands again.

REMOVE THE HOOKS
    hooks="$(git rev-parse --git-path hooks)"
    for h in pre-commit commit-msg; do
      f="$hooks/$h"
      if [ -e "$f.chained" ]; then mv "$f.chained" "$f"; else rm "$f"; fi
    done
EOF
}

generic=(
  'token-github gh[pousr]_[A-Za-z0-9]{20,}'
  'token-github-pat github_pat_[A-Za-z0-9_]{20,}'
  'token-anthropic sk-ant-[A-Za-z0-9_-]{20,}'
  'token-aws AKIA[A-Z0-9]{16}'
  'token-slack xox[bp]-[A-Za-z0-9-]{10,}'
  'private-key BEGIN [A-Z ]*PRIVATE KEY'
  'credential-url [A-Za-z][A-Za-z0-9+.-]*://[^/ @:"'"'"'<$]+:[^/ @"'"'"'<${][^/ @"'"'"']*@'
  'home-path (^|[^A-Za-z0-9_.~-])/(Users|home)/[A-Za-z0-9][A-Za-z0-9._-]*/'
  'email [A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}'
  'mission-id (^|[^A-Za-z0-9_-])M-[A-Z][A-Z0-9]*(-[A-Z0-9]+)+'
  'id-cse cse_01[A-Za-z0-9]{20,}'
  'id-session session_01[A-Za-z0-9]{20,}'
  'id-env env_01[A-Za-z0-9]{20,}'
  'id-session-uuid ([Ss]ession[_-]?[Ii][Dd]["'"'"']?[ ]*[:=][ ]*["'"'"']?|:session:[a-z-]+:)[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}'
  'proxy-address [Pp]roxy (at |on )?[0-9]{1,3}(\.[0-9]{1,3}){3}:[0-9]+'
  'phrase-egress-proxy egress proxy'
  'phrase-allowed-domains [Aa]llowed domains'
  'phrase-deployment-rules deployment rules'
  'phrase-secrets-in-environment (secrets?|tokens?|keys?) (is|are)( both| all)? in the GitHub environment'
  'phrase-token-in-the personal access token in the'
  'phrase-token-in-environment token in the .* [Ee]nvironment'
  'phrase-token-scope personal access token with'
  'phrase-secret-location (key|token|password|credentials?) (stays|is|are|lives?|is stored|is kept|are stored|are kept) in the secret'
  'phrase-proxy-blocks proxy blocks'
  'phrase-network-access Network access setting'
)

message_only=(
  'task-id (^|[^A-Za-z0-9_-])T-[0-9]+'
  'agent-session-trailer ^[Aa]gent-[Ss]ession:'
)

anchors=(
  'ghp_' 'gho_' 'ghu_' 'ghs_' 'ghr_' 'github_pat_' 'sk-ant-' 'AKIA' 'xoxb-' 'xoxp-'
  'PRIVATE KEY' '@' '/Users/' '/home/' 'cse_01' 'session_01' 'env_01' 'ession' 'roxy'
  'M-' 'llowed domains' 'deployment rules' 'in the GitHub environment' 'token in the'
  'personal access token' 'in the secret' 'Network access setting'
)

neutralise() {
  local letter repeated=""
  for letter in A B C D E F G H I J K L M N O P Q R S T U V W X Y Z a b c d e f g h i j k l m n o p q r s t u v w x y z; do
    repeated="$repeated|$letter{19,}"
  done
  sed -E \
    -e 's/["'"'"']-----BEGIN [A-Z ]*PRIVATE KEY-----["'"'"']/_/g' \
    -e 's#/Users/a\.b/#_#g' \
    -e 's#/home/(user|jane|u)/#_#g' \
    -e 's#://user@#://#g' \
    -e 's#\$[A-Z_]+@# #g' \
    -e 's#/(home/(me|user2|node|linuxbrew)|Users/you)/#_#g' \
    -e 's/noreply@anthropic\.com/_/g' \
    -e 's/(^|[^A-Za-z0-9_-])M-(XXX-)?EXAMPLE(-[A-Z0-9]+)+/\1_/g' \
    -e 's#(://[^/ @:"'"'"'<$]+:[^/ @"'"'"'<${][^/ @"'"'"']*@)#\1 #g' \
    -e 's/git@([A-Za-z0-9.-]+)/\1/g' \
    -e 's/[A-Za-z0-9._%+-]+@(([A-Za-z0-9-]+\.)*([Ee]xample\.(com|org|net)|users\.noreply\.github\.com|test|invalid|example|localhost))(\.?[^A-Za-z0-9.-]|\.?$)/_\5/g' \
    -e '/^[[:space:]]*([Cc]o-[Aa]uthored-[Bb]y|[Ss]igned-[Oo]ff-[Bb]y):/s/<[^<>]*noreply[^<>]*>/_/g' \
    -e "s/(cse|session|env)_01(${repeated#|})[0-9]/_/g" \
    -e 's/[0-9a-fA-F]{8}-0000-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}/_/g'
}

emit='
  function emit(loc, text) {
    if (index(text, "privacy-ok")) { skipped++; return }
    print loc > L
    print text > T
    if (ismsg) { print loc > ML; print text > MT }
  }
  END { print skipped + 0 > S }
'

collect() {
  awk -v L="$tmp/locs" -v T="$tmp/texts" -v ML="$tmp/msg.locs" -v MT="$tmp/msg.texts" \
    -v S="$tmp/skipped" "$emit$1"
}

collect_git() {
  collect '
    /^\001/ { sha = substr($0, 2) ":"; inmsg = 1; mn = 0; hdr = 0; skip = 1; next }
    inmsg && /^\002$/ { inmsg = 0; next }
    inmsg { mn++; ismsg = 1; emit(sha "message:" mn, $0); ismsg = 0; next }
    /^diff --git / { hdr = 1; skip = 0; newfile = 0; file = ""; next }
    hdr && /^new file mode / { newfile = 1; next }
    hdr && /^\+\+\+ / {
      p = substr($0, 5)
      sub(/\t$/, "", p)
      if (p ~ /^"/) p = substr(p, 2, length(p) - 2)
      if (p == "/dev/null") { skip = 1; next }
      sub(/^b\//, "", p)
      file = p
      base = p
      sub(/.*\//, "", base)
      if (base == "Cargo.lock" || p == "ops/local/check-private-terms.sh" || p == "ops/local/check-private-terms-test.sh") skip = 1
      else if (newfile) emit(sha file ":name", file)
      next
    }
    /^@@ / {
      hdr = 0
      if (match($0, /\+[0-9]+/)) ln = substr($0, RSTART + 1, RLENGTH - 1) + 0
      next
    }
    hdr || skip { next }
    /^\+/ { emit(sha file ":" ln, substr($0, 2)); ln++ }
  '
}

collect_message() {
  collect '
    /^# -+ >8 -+/ { exit }
    /^#/ { next }
    { ismsg = 1; emit("message:" NR, $0) }
  ' < "$1"
}

collect_stdin() {
  collect '{ emit("stdin:" NR, $0) }'
}

locate() {
  awk '
    NR == FNR { i = index($0, "\t"); loc[NR] = i ? substr($0, 1, i - 1) : $0; next }
    {
      i = index($0, ":")
      print loc[substr($0, 1, i - 1) + 0] "\t" substr($0, i + 1)
    }
  ' "$1" "$2" > "$3"
}

matches=0

scan_generic() {
  local entry loc text name
  printf '%s\n' "${anchors[@]}" > "$tmp/anchors.pat"
  grep -naF -f "$tmp/anchors.pat" "$tmp/texts" > "$tmp/anchored.raw"
  [ -s "$tmp/anchored.raw" ] || return 0
  locate "$tmp/locs" "$tmp/anchored.raw" "$tmp/anchored"
  printf '%s\n' "${generic[@]#* }" > "$tmp/generic.pat"
  sed $'s/^[^\t]*\t//' "$tmp/anchored" | neutralise | grep -onaE -f "$tmp/generic.pat" > "$tmp/generic.raw"
  [ -s "$tmp/generic.raw" ] || return 0
  locate "$tmp/anchored" "$tmp/generic.raw" "$tmp/generic.hits"
  while IFS=$'\t' read -r loc text; do
    name=generic
    for entry in "${generic[@]}"; do
      if [[ $text =~ ${entry#* } ]]; then
        name="${entry%% *}"
        break
      fi
    done
    printf '%s: %s: %s\n' "$loc" "$name" "$text"
    matches=$((matches + 1))
  done < "$tmp/generic.hits"
}

scan_message() {
  local entry raw loc text
  [ -s "$tmp/msg.texts" ] || return 0
  for entry in "${message_only[@]}"; do
    printf '%s\n' "${entry#* }" > "$tmp/message.pat"
    grep -onaE -f "$tmp/message.pat" "$tmp/msg.texts" > "$tmp/message.raw" || continue
    locate "$tmp/msg.locs" "$tmp/message.raw" "$tmp/message.hits"
    while IFS=$'\t' read -r loc text; do
      printf '%s: %s: %s\n' "$loc" "${entry%% *}" "$text"
      matches=$((matches + 1))
    done < "$tmp/message.hits"
  done
}

scan_private() {
  local file="${TSK_PRIVATE_TERMS:-${XDG_CONFIG_HOME:-${HOME:-}/.config}/tsk/private-terms.txt}"
  local line n=0 i loc text name
  local terms=() numbers=()
  if [ ! -f "$file" ]; then
    echo "check-private-terms: the private terms list is missing; only the generic patterns ran" >&2
    return 0
  fi
  shopt -s nocasematch
  while IFS= read -r line || [ -n "$line" ]; do
    n=$((n + 1))
    line="${line%$'\r'}"
    case "$line" in
      '' | '#'*) continue ;;
    esac
    [[ x =~ $line ]]
    if [ "$?" -eq 2 ]; then
      echo "check-private-terms: line $n of the private terms list is not a valid expression; it was skipped" >&2
      continue
    fi
    terms+=("$line")
    numbers+=("$n")
  done < "$file"
  if [ "${#terms[@]}" -eq 0 ]; then
    shopt -u nocasematch
    return 0
  fi
  printf '%s\n' "${terms[@]}" > "$tmp/private.pat"
  grep -onaiE -f "$tmp/private.pat" "$tmp/texts" > "$tmp/private.raw" 2> /dev/null
  if [ -s "$tmp/private.raw" ]; then
    locate "$tmp/locs" "$tmp/private.raw" "$tmp/private.hits"
    while IFS=$'\t' read -r loc text; do
      name=private-term
      for i in "${!terms[@]}"; do
        if [[ $text =~ ${terms[$i]} ]]; then
          name="private-term:${numbers[$i]}"
          break
        fi
      done
      printf '%s: %s: %s\n' "$loc" "$name" "$text"
      matches=$((matches + 1))
    done < "$tmp/private.hits"
  fi
  shopt -u nocasematch
}

fail_usage() {
  echo "check-private-terms: $1" >&2
  echo "Run check-private-terms.sh --help for the usage." >&2
  exit 2
}

mode=staged
target=""
case "${1:-}" in
  '') ;;
  -h | --help)
    usage
    exit 0
    ;;
  --stdin)
    [ "$#" -eq 1 ] || fail_usage "--stdin takes no argument"
    mode=stdin
    ;;
  --range)
    [ "$#" -eq 2 ] && [ -n "$2" ] || fail_usage "--range needs one revision range"
    mode=range
    target="$2"
    ;;
  -*)
    fail_usage "unknown option: $1"
    ;;
  *)
    [ "$#" -eq 1 ] || fail_usage "expected one message file"
    [ -f "$1" ] || fail_usage "no such message file: $1"
    mode=message
    target="$1"
    ;;
esac

tmp="$(mktemp -d "${TMPDIR:-/tmp}/check-private-terms.XXXXXX")" || exit 2
cleanup() {
  rm -f "$tmp"/*
  rmdir "$tmp"
}
trap cleanup EXIT

: > "$tmp/locs"
: > "$tmp/texts"
: > "$tmp/msg.locs"
: > "$tmp/msg.texts"

case "$mode" in
  stdin)
    collect_stdin
    ;;
  message)
    collect_message "$target"
    ;;
  staged)
    git -c core.quotePath=false diff --cached -U0 --no-color --no-ext-diff \
      --src-prefix=a/ --dst-prefix=b/ > "$tmp/raw" || fail_usage "git diff --cached failed"
    collect_git < "$tmp/raw"
    ;;
  range)
    git -c core.quotePath=false log --no-color -p -U0 --no-ext-diff \
      --src-prefix=a/ --dst-prefix=b/ --format='%x01%h%n%B%n%x02' "$target" -- > "$tmp/raw" \
      || fail_usage "git log failed for the range: $target"
    collect_git < "$tmp/raw"
    ;;
esac

if [ -s "$tmp/texts" ]; then
  scan_generic
  scan_message
  scan_private
fi

skipped=0
IFS= read -r skipped < "$tmp/skipped"

if [ "$skipped" -gt 0 ]; then
  echo "check-private-terms: $skipped line(s) skipped for the marker privacy-ok" >&2
fi

if [ "$matches" -eq 0 ]; then
  exit 0
fi

if [ "${TSK_PRIVACY_OVERRIDE:-}" = "1" ]; then
  echo "check-private-terms: $matches match(es); TSK_PRIVACY_OVERRIDE=1 is set, so the check passes" >&2
  exit 0
fi

echo "check-private-terms: $matches match(es) of private setup details. Remove them, or mark a line with privacy-ok, or set TSK_PRIVACY_OVERRIDE=1 for a deliberate exception." >&2
exit 1
