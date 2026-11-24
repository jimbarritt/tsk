#!/usr/bin/env bash
set -euo pipefail

keygen="${TSK_RELEASE_KEYGEN:-ssh-keygen}"
key="${TSK_RELEASE_KEY:-}"

fail() {
  echo "error: $1" >&2
  exit 1
}

[ -t 0 ] && [ -t 1 ] || fail "run this recipe in an interactive terminal"
command -v "$keygen" >/dev/null 2>&1 || fail "$keygen is not found: set TSK_RELEASE_KEYGEN to the ssh-keygen program to sign with"
[ -n "$key" ] || fail "set TSK_RELEASE_KEY to the path of the signing key"
[ -f "$key" ] || fail "the signing key $key does not exist"

git fetch --quiet origin main
sha="$(git rev-parse origin/main)"
version="$(git show origin/main:Cargo.toml | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1)"
[ -n "$version" ] || fail "no workspace version in Cargo.toml on origin/main"
tag="v$version"

if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1; then
  fail "$tag already exists on origin: bump the version first"
fi

previous="$(git describe --tags --abbrev=0 --match 'v*' "$sha" 2>/dev/null || true)"
echo "Release $tag at origin/main ${sha:0:12}"
echo
if [ -n "$previous" ]; then
  echo "Commits since $previous:"
  git log --no-merges --format='  %h %s' "$previous..$sha"
else
  echo "No earlier release tag."
fi
echo
echo "The next step signs the tag."
echo
printf 'Type the version (%s) to sign and push the tag: ' "$version"
read -r answer
[ "$answer" = "$version" ] || fail "the version typed does not match $version: nothing signed"

git -c gpg.format=ssh -c "gpg.ssh.program=$keygen" -c "user.signingkey=$key" \
  tag -s -m "tsk $version" "$tag" "$sha"

git push origin "refs/tags/$tag"
echo
echo "Pushed $tag. Watch the run: https://github.com/jimbarritt/tsk/actions/workflows/release.yml"
