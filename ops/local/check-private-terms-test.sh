#!/usr/bin/env bash
set -u
here="$(cd "$(dirname "$0")" && pwd)"
checker="$here/check-private-terms.sh"
work="$(mktemp -d "${TMPDIR:-/tmp}/check-private-terms-test.XXXXXX")"
cleanup() {
  cd /
  find "$work" -depth -delete
}
trap cleanup EXIT

terms="$work/private-terms.txt"
printf '%s\n' '# widgets' '' 'acme-secret-repo' 'acme-hidden\.example' 'other-hidden-term' > "$terms"
export TSK_PRIVATE_TERMS="$terms"
unset TSK_PRIVACY_OVERRIDE

passed=0
failed=0
out=""
status=0

ok() { passed=$((passed + 1)); }
bad() {
  failed=$((failed + 1))
  echo "FAIL: $1"
  [ -n "${2:-}" ] && echo "      $2"
}

rep() {
  local s
  s="$(printf "%${2}s" '')"
  printf '%s' "${s// /$1}"
}

run_stdin() {
  out="$(printf '%s\n' "$@" | "$checker" --stdin 2>&1)"
  status=$?
}

blocks() {
  local name="$1" pattern="$2" line="$3"
  run_stdin "$line"
  if [ "$status" -eq 1 ] && printf '%s' "$out" | grep -qF ": $pattern: "; then ok; else bad "$name" "exit $status: $out"; fi
}

allows() {
  local name="$1" line="$2"
  run_stdin "$line"
  if [ "$status" -eq 0 ]; then ok; else bad "$name" "exit $status: $out"; fi
}

expect_status() {
  if [ "$status" -eq "$2" ]; then ok; else bad "$1" "exit $status, expected $2: $out"; fi
}

expect_output() {
  if printf '%s' "$out" | grep -qF -- "$2"; then ok; else bad "$1" "no '$2' in: $out"; fi
}

expect_no_output() {
  if printf '%s' "$out" | grep -qF -- "$2"; then bad "$1" "found '$2' in: $out"; else ok; fi
}

now_ms() {
  if [ -n "${EPOCHREALTIME:-}" ]; then
    local t="${EPOCHREALTIME/[.,]/}"
    echo "$((t / 1000))"
  elif command -v perl > /dev/null 2>&1; then
    perl -MTime::HiRes=time -e 'printf "%d\n", time() * 1000'
  elif command -v python3 > /dev/null 2>&1; then
    python3 -c 'import time; print(int(time.time() * 1000))'
  else
    echo "$(($(date +%s) * 1000))"
  fi
}

mixed="aB3dE5gH7jK9mN1pQ3sT5v"
gh="gh"
fake_ghp="${gh}p_$(rep a 36)"
fake_gho="${gh}o_$(rep b 36)"
fake_ghs="${gh}s_$(rep c 36)"
fake_ghu="${gh}u_$(rep d 36)"
fake_pat="github_""pat_11$(rep A 20)_$(rep z 30)"
fake_ant="sk-""ant-api03-$(rep q 40)"
fake_aws="AK""IA$(rep Q 16)"
fake_xoxb="xo""xb-1234567890-$(rep k 12)"
fake_xoxp="xo""xp-1234567890-$(rep k 12)"
key_header="-----BEGIN OPENSSH PRIV""ATE KEY-----"
fake_uuid="1b2c3d4e-5f60-4a7b-8c9d-0e1f2a3b4c5d"

blocks "a ghp_ token is blocked" token-github "token = $fake_ghp"
blocks "a gho_ token is blocked" token-github "token = $fake_gho"
blocks "a ghs_ token is blocked" token-github "token = $fake_ghs"
blocks "a ghu_ token is blocked" token-github "token = $fake_ghu"
allows "the bare ghp_ prefix is allowed" "the placeholder ${gh}p_ prefix is documented as a token form"
blocks "a github_pat_ token is blocked" token-github-pat "GH_TOKEN=$fake_pat"
allows "the bare github_pat_ prefix is allowed" "a fine-grained token starts with github_""pat_ and then the id"
blocks "an sk-ant- token is blocked" token-anthropic "key: $fake_ant"
allows "the bare sk-ant- prefix is allowed" "the key starts with sk-""ant- and then the body"
blocks "an AKIA key id is blocked" token-aws "AWS key $fake_aws"
allows "AKIA with fewer than 16 characters is allowed" "the prefix AK""IA12345 is too short"
blocks "an xoxb- token is blocked" token-slack "slack: $fake_xoxb"
blocks "an xoxp- token is blocked" token-slack "slack: $fake_xoxp"
allows "the bare xoxb- prefix is allowed" "a bot token starts with xo""xb- and then the body"
blocks "a private key header is blocked" private-key "$key_header"
blocks "a private key header with a key body is blocked" private-key "\"$key_header\\nb3BlbnNzaC1rZXktdjEAAAAA\""
allows "a quoted private key header alone is allowed" "const HEADER: &str = \"$key_header\";"
blocks "a URL with a user and a password is blocked" credential-url "git clone https://user:hunter2@git.example.com/acme/widgets.git"
allows "a URL with a port is allowed" "curl https://git.example.com:8443/acme/widgets"
allows "a URL with a variable for the password is allowed" 'git clone https://x-access-token:${GH_TOKEN}@git.example.com/acme/widgets.git'
blocks "a /Users home path is blocked" home-path 'let p = "/Users/realperson/Code/widgets";'
blocks "a /home home path is blocked" home-path 'cd /home/realperson/widgets'
allows "the placeholder /Users/a.b/ is allowed" 'Path::new("/Users/a.b/trees/repo/fox_owl")'
allows "the placeholder /Users/<name>/ is allowed" 'the path is /Users/<name>/Library'
allows "the placeholder /home/user/ is allowed" 'cd /home/user/widgets'
allows "the placeholder /home/<user>/ is allowed" 'the path is /home/<user>/.config'
allows "the placeholder /home/jane/ is allowed" 'cd /home/jane/widgets'
allows "the placeholder /home/u/ is allowed" 'cd /home/u/widgets'
allows "the path /root/ is allowed" 'cd /root/widgets'
blocks "an email address is blocked" email 'contact: first.last@mailhost.io'
allows "an address at users.noreply.github.com is allowed" 'robot: 12345+acme-robots@users.noreply.github.com'
allows "an address at example.com is allowed" 'mail robots@example.com.'
allows "an address at example.test is allowed" 'robots@example.test'
allows "an address at example.org is allowed" 'robots@example.org, robots@example.com'
allows "an address at localhost is allowed" 'root@localhost'
allows "an address at invalid is allowed" 'nobody@invalid and nobody@host.invalid'
allows "a noreply address in a Co-Authored-By trailer is allowed" 'Co-Authored-By: Some Robot <noreply@vendor.io>'
allows "a noreply address in a Signed-off-by trailer is allowed" 'Signed-off-by: Some Robot <robot-noreply@vendor.io>'
blocks "a personal address in a Co-Authored-By trailer is blocked" email 'Co-Authored-By: A Person <a.person@vendor.io>'
blocks "a noreply address outside a trailer is blocked" email 'send it to noreply@vendor.io'
blocks "an address at a domain that only starts with example.com is blocked" email 'robots@example.com.vendor.io'
allows "an SSH remote is allowed" '"git@git.example.net:acme/widgets.git"'
blocks "a mission id is blocked" mission-id 'the work of M-XXX-ZA T-30'
blocks "a mission id with a number is blocked" mission-id 'see M-XXX-ZB-03 for the check'
blocks "a mission id in backticks is blocked" mission-id 'the mission `M-XXX-ZC-01` ran it'
allows "the example mission id is allowed" 'the mission M-EXAMPLE-02 has a task'
allows "a two letter example mission id is allowed" 'the mission M-EXAMPLE-BA has a task'
allows "a test data mission id with a prefix is allowed" 'the mission M-XXX-EXAMPLE-AA'
allows "a part of a test data mission is allowed" 'M-XXX-EXAMPLE-AA-02 and M-XXX-EXAMPLE-AB'
blocks "a mission id beside an allowed id is blocked" mission-id 'M-XXX-EXAMPLE-AA and M-XXX-ZA'
blocks "a mission id outside the test data scheme is blocked" mission-id 'the mission M-OTHER-AA'
blocks "a mission id that only starts like an example is blocked" mission-id 'the mission M-EXAMPLEQ-ZZ'
blocks "the test data prefix without EXAMPLE is blocked" mission-id 'the mission M-XXX-ZZZ'
allows "a task id in a line that is not a message is allowed" 'the output shows T-01'
allows "a session trailer in a line that is not a message is allowed" 'Agent-Session: urn:tsk:session:claude-cli:s1'
allows "the single segment id is allowed" 'the mission M-A and the mission M-T'
allows "a word that ends in M- is allowed" 'the ITEM-EXAMPLE-ZD entry'
blocks "a cse_01 identifier is blocked" id-cse "Agent-Session: urn:tsk:session:claude-cloud:cse_01$mixed"
allows "a placeholder cse_01 identifier is allowed" 'fn cse_id() -> &str { "cse_01AAAAAAAAAAAAAAAAAAAAAAA1" }'
blocks "a session_01 identifier is blocked" id-session "session_id: session_01$mixed"
allows "the bare session_01 prefix is allowed" 'a session id starts with session_01 and then 22 characters'
blocks "an env_01 identifier is blocked" id-env "environment_id: env_01$mixed"
allows "the bare env_01 prefix is allowed" 'an environment id starts with env_01 and then 22 characters'
blocks "a session UUID is blocked" id-session-uuid "\"session_id\": \"$fake_uuid\""
allows "a placeholder session UUID is allowed" 'session_id: abcd1234-0000-4000-8000-000000000000'
allows "a UUID that is not a session id is allowed" "uid: Some(\"$fake_uuid\")"
blocks "a proxy address is blocked" proxy-address 'proxy 10.0.0.1:4000 allows only some hosts'
allows "a proxy with no address is allowed" 'the proxy setting has a default'
blocks "the phrase egress proxy is blocked" phrase-egress-proxy 'its egress proxy rejects the host'
blocks "the phrase egress proxy at the end of a line is blocked" phrase-egress-proxy 'the host is behind an egress proxy'
allows "the word egress alone is allowed" 'egress traffic has a cost'
blocks "the phrase allowed domains is blocked" phrase-allowed-domains 'the list of allowed domains has the host'
blocks "the phrase Allowed domains is blocked" phrase-allowed-domains 'add the host under Allowed domains'
allows "the phrase allowed values is allowed" 'the allowed values are on and off'
blocks "the phrase deployment rules is blocked" phrase-deployment-rules "The staging area's deployment rules admit trunk"
allows "the phrase deployment steps is allowed" 'the deployment steps are in the guide'
blocks "the phrase secrets are in the GitHub environment is blocked" phrase-secrets-in-environment 'The widget secrets are in the GitHub environment staging'
blocks "the phrase tokens are both in the GitHub environment is blocked" phrase-secrets-in-environment 'the two tokens are both in the GitHub environment staging'
allows "the phrase a GitHub environment is allowed" 'a GitHub environment can have reviewers'
blocks "the phrase personal access token in the is blocked" phrase-token-in-the 'WIDGET_PAT, a personal access token in the widgets store'
allows "the phrase personal access token alone is allowed" 'a personal access token has an expiry date'
blocks "the phrase token in the ... environment is blocked" phrase-token-in-environment 'the token in the widgets Environment covers it'
blocks "the phrase token in the ... environment in lower case is blocked" phrase-token-in-environment 'the token in the widgets environment covers it'
allows "the phrase token in the request is allowed" 'the token in the request header'
blocks "the phrase personal access token with is blocked" phrase-token-scope 'A fine-grained personal access token with read and write access to the contents'
blocks "the phrase key stays in the secret is blocked" phrase-secret-location 'the robot key stays in the secret WIDGET_KEY'
allows "the phrase key is in the file is allowed" 'the key is in the file that the option names'
blocks "the phrase proxy blocks is blocked" phrase-proxy-blocks 'the proxy blocks the host'
allows "the phrase proxy forwards is allowed" 'the proxy forwards the request'
blocks "the phrase Network access setting is blocked" phrase-network-access 'change the Network access setting'
allows "the phrase network access alone is allowed" 'the test needs no network access'

blocks "a private term is blocked" private-term:3 'url = "https://git.example.com/acme/acme-secret-repo"'
blocks "a private term is blocked without regard to case" private-term:3 'see ACME-Secret-Repo'
blocks "a private term that is an expression is blocked" private-term:4 'mail the acme-hidden.example host'
allows "a term that is not in the private list is allowed" 'url = "https://git.example.com/acme/acme-public-repo"'
allows "a comment line of the private list is not a term" 'widgets'
allows "a blank line of the private list is not a term" 'any line at all'

run_stdin 'clean line' 'see acme-secret-repo'
expect_status "a private match exits 1" 1
expect_no_output "a report never prints another private term" 'other-hidden-term'
expect_no_output "a report never prints the path of the private list" "$terms"

run_stdin 'a clean line' 'another clean line'
expect_status "clean input exits 0" 0
expect_no_output "clean input prints nothing" 'check-private-terms'

run_stdin 'clean' 'mail first.last@mailhost.io' 'cd /home/realperson/widgets and see acme-secret-repo'
expect_status "three matches exit 1" 1
expect_output "the report has the line number and the pattern name of the first match" 'stdin:2: email: first.last@mailhost.io'
expect_output "the report has the second match" 'stdin:3: home-path: '
expect_output "the report has the private match" 'stdin:3: private-term:3: acme-secret-repo'
expect_output "the summary counts every match" '3 match(es)'

out="$(printf '%s\n' 'mail first.last@mailhost.io' | TSK_PRIVACY_OVERRIDE=1 "$checker" --stdin 2>&1)"
status=$?
expect_status "the override exits 0" 0
expect_output "the override still prints the match" 'stdin:1: email: first.last@mailhost.io'

run_stdin 'mail first.last@mailhost.io privacy-ok' 'see acme-secret-repo # privacy-ok' 'clean'
expect_status "lines with the marker privacy-ok are skipped" 0
expect_output "the count of skipped lines is printed" '2 line(s) skipped'

run_stdin 'mail first.last@mailhost.io privacy-ok' 'cd /home/realperson/widgets'
expect_status "a line with no marker is still blocked beside a marked line" 1

out="$(printf '%s\n' 'see acme-secret-repo' | TSK_PRIVATE_TERMS="$work/none.txt" "$checker" --stdin 2>&1)"
status=$?
expect_status "a missing private list does not fail" 0
expect_output "a missing private list is reported" 'private terms list is missing'
out="$(printf '%s\n' 'mail first.last@mailhost.io' | TSK_PRIVATE_TERMS="$work/none.txt" "$checker" --stdin 2>&1)"
status=$?
expect_status "the generic patterns run with a missing private list" 1

mkdir -p "$work/xdg/tsk"
cp "$terms" "$work/xdg/tsk/private-terms.txt"
out="$(printf '%s\n' 'see acme-secret-repo' | env -u TSK_PRIVATE_TERMS XDG_CONFIG_HOME="$work/xdg" "$checker" --stdin 2>&1)"
status=$?
expect_status "the private list is read from XDG_CONFIG_HOME" 1

printf '%s\n' 'acme-secret-repo' 'broken[' > "$work/broken-terms.txt"
out="$(printf '%s\n' 'see acme-secret-repo' | TSK_PRIVATE_TERMS="$work/broken-terms.txt" "$checker" --stdin 2>&1)"
status=$?
expect_status "an invalid private expression does not hide the valid ones" 1
expect_output "an invalid private expression is reported by line number" 'line 2 of the private terms list'

out="$("$checker" --bogus 2>&1)"
status=$?
expect_status "an unknown option exits 2" 2
out="$("$checker" --range 2>&1)"
status=$?
expect_status "--range with no range exits 2" 2
out="$("$checker" "$work/no-such-message" 2>&1)"
status=$?
expect_status "a missing message file exits 2" 2
out="$("$checker" --help 2>&1)"
status=$?
expect_status "--help exits 0" 0
expect_output "--help has the hook instructions" 'INSTALL AS HOOKS'

first="$(printf '%s\n' 'mail first.last@mailhost.io' 'see acme-secret-repo' | "$checker" --stdin 2>&1)"
second="$(printf '%s\n' 'mail first.last@mailhost.io' 'see acme-secret-repo' | "$checker" --stdin 2>&1)"
if [ "$first" = "$second" ]; then ok; else bad "the same input gives the same output"; fi

repo="$work/repo"
mkdir "$repo"
cd "$repo" || exit 1
git init -q .
git config user.name "Test Person"
git config user.email "test@example.test"
git config commit.gpgsign false
git config core.hooksPath "$work/no-hooks"

run_staged() {
  out="$("$checker" "$@" 2>&1)"
  status=$?
}

run_staged
expect_status "an empty staged diff exits 0" 0

printf '%s\n' 'line one' 'cd /home/realperson/widgets' 'line three' > notes.txt
git add notes.txt
git commit -q -m "Add notes"
run_staged
expect_status "a committed line is not checked again" 0

printf '%s\n' 'line one' 'cd /home/realperson/widgets' 'line three' 'line four' 'see acme-secret-repo' > notes.txt
git add notes.txt
run_staged
expect_status "a staged private term exits 1" 1
expect_output "the report has the file and the line of the staged match" 'notes.txt:5: private-term:3: acme-secret-repo'
expect_no_output "an unchanged line of a changed file is not reported" 'notes.txt:2'
git commit -q -m "Add a term"

mkdir -p crate ops/local
printf '%s\n' 'source = "first.last@mailhost.io"' > Cargo.lock
printf '%s\n' 'source = "first.last@mailhost.io"' > crate/Cargo.lock
printf '%s\n' 'first.last@mailhost.io' > ops/local/check-private-terms.sh
printf '%s\n' 'first.last@mailhost.io' > ops/local/check-private-terms-test.sh
printf 'first.last@mailhost.io\0\1\2binary\n' > image.bin
git add .
run_staged
expect_status "Cargo.lock, the two check scripts and a binary file are not checked" 0
git commit -q -m "Add files that are not checked"

printf '%s\n' 'clean' > acme-secret-repo.md
git add acme-secret-repo.md
run_staged
expect_status "a private term in the path of a new file exits 1" 1
expect_output "the report names the path of the new file" 'acme-secret-repo.md:name: private-term:3'
git commit -q -m "Add a file with a private name"

printf '%s\n' 'Subject line' '' 'Body that names acme-secret-repo.' '# a comment that names first.last@mailhost.io' \
  '# ------------------------ >8 ------------------------' 'diff with /home/realperson/widgets' > "$work/message"
run_staged "$work/message"
expect_status "a private term in a commit message exits 1" 1
expect_output "the report has the line of the message" 'message:3: private-term:3: acme-secret-repo'
expect_no_output "a comment line of the message is not checked" 'mailhost'
expect_no_output "the lines after the scissors line are not checked" 'home-path'

printf '%s\n' 'Subject line' '' 'A clean body.' '' 'Co-Authored-By: Some Robot <noreply@vendor.io>' > "$work/message"
run_staged "$work/message"
expect_status "a clean commit message exits 0" 0

printf '%s\n' 'Finish T-12 of the work' '' 'A body that names UTF-8 and ARGT-3.' '' 'Agent-Session: urn:tsk:session:claude-cli:s1' > "$work/message"
run_staged "$work/message"
expect_status "a task id and a session trailer in a message exit 1" 1
expect_output "a task id in a message is reported" 'message:1: task-id: '
expect_output "a session trailer in a message is reported" 'message:5: agent-session-trailer: Agent-Session:'
expect_output "a word that holds T- and a digit is not a task id" '2 match(es)'

printf '%s\n' 'Record M-XXX-ZA' > "$work/message"
run_staged "$work/message"
expect_output "a mission id in a message is reported" 'message:1: mission-id: '

printf '%s\n' 'Stop writing the Agent-Session trailer for M-XXX-EXAMPLE-AA' > "$work/message"
run_staged "$work/message"
expect_status "a message that names the trailer and a test data mission exits 0" 0

printf '%s\n' 'T-01 is example output' > message
git add message
run_staged
expect_status "a task id in the content of a file named message is allowed" 0
git commit -q -m "Add example output"

printf '%s\n' 'see M-XXX-ZA' > mission.txt
git add mission.txt
run_staged
expect_output "a mission id in a staged line is reported" 'mission.txt:1: mission-id: '
git commit -q -m "Add a mission line"

git commit -q --allow-empty -m "Finish T-7"
sha="$(git rev-parse --short HEAD)"
run_staged --range HEAD~1..HEAD
expect_output "--range reports a task id in a message" "$sha:message:1: task-id: "

git commit -q --allow-empty -m "Mention first.last@mailhost.io in a message"
sha="$(git rev-parse --short HEAD)"
run_staged --range HEAD
expect_status "--range over a history with matches exits 1" 1
expect_output "--range reports a message with the commit" "$sha:message:1: email: first.last@mailhost.io"
expect_output "--range reports an added line with the commit and the file" ':notes.txt:5: private-term:3: acme-secret-repo'
expect_output "--range reports a line of the first commit" ':notes.txt:2: home-path: '
run_staged --range HEAD~1..HEAD
expect_output "--range limits the check to the range" '1 match(es)'
run_staged --range no-such-revision
expect_status "--range with an unknown revision exits 2" 2

i=0
: > big.txt
while [ "$i" -lt 200 ]; do
  i=$((i + 1))
  echo "line $i of a typical change with a path src/module_$i.rs and a URL https://example.com/page/$i" >> big.txt
done
git add big.txt
best=999999
for attempt in 1 2 3; do
  start="$(now_ms)"
  "$checker" > /dev/null 2>&1
  status=$?
  end="$(now_ms)"
  elapsed=$((end - start))
  [ "$elapsed" -lt "$best" ] && best="$elapsed"
done
expect_status "a clean staged diff of 200 lines exits 0" 0
if [ "$best" -lt 300 ]; then ok; else bad "a staged diff of 200 lines is checked in under 300 ms" "took $best ms"; fi
echo "timing: staged diff of 200 clean lines: $best ms (best of 3)"

echo "see acme-secret-repo and first.last@mailhost.io" >> big.txt
git add big.txt
best=999999
for attempt in 1 2 3; do
  start="$(now_ms)"
  "$checker" > /dev/null 2>&1
  status=$?
  end="$(now_ms)"
  elapsed=$((end - start))
  [ "$elapsed" -lt "$best" ] && best="$elapsed"
done
expect_status "a staged diff of 201 lines with matches exits 1" 1
if [ "$best" -lt 300 ]; then ok; else bad "a staged diff of 201 lines with matches is checked in under 300 ms" "took $best ms"; fi
echo "timing: staged diff of 201 lines with 2 matches: $best ms (best of 3)"

echo "passed: $passed, failed: $failed"
[ "$failed" -eq 0 ]
