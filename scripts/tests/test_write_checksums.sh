#!/usr/bin/env bash
# Harness for scripts/write-checksums.sh: runs it on scratch release folders.
# Aggregate reporter: every check runs, so -e is off.
set -uo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCRIPT="$HERE/../write-checksums.sh"
WORK="$(mktemp -d)" || exit 1
trap 'rm -rf "$WORK"' EXIT
fails=0

check() {
  local name="$1"
  shift
  if "$@"; then echo "ok   $name"; else echo "FAIL $name"; fails=$((fails + 1)); fi
}
exits() {
  local want="$1" got=0
  shift
  "$@" >/dev/null 2>&1 || got=$?
  [ "$got" -eq "$want" ]
}
verifies() { (cd "$1" && shasum -a 256 -c SHA256SUMS >/dev/null 2>&1); }
rejects() { ! verifies "$1"; }
lines_are() { [ "$(grep -c . "$1/SHA256SUMS")" -eq "$2" ]; }
no_paths() { ! grep -q / "$1/SHA256SUMS"; }

mkdir -p "$WORK/release" "$WORK/empty"
echo binary > "$WORK/release/ops-v1.2.3-macos-arm64"
echo script > "$WORK/release/install.sh"

check "writes checksums" exits 0 bash "$SCRIPT" "$WORK/release"
check "lists every asset" lines_are "$WORK/release" 2
check "names files without a folder" no_paths "$WORK/release"
cp -R "$WORK/release" "$WORK/download"
check "verifies in a download folder" verifies "$WORK/download"
check "second run exits 0" exits 0 bash "$SCRIPT" "$WORK/release"
check "second run does not list SHA256SUMS" lines_are "$WORK/release" 2
echo tampered > "$WORK/download/install.sh"
check "a changed asset fails verification" rejects "$WORK/download"
check "an empty folder exits 1" exits 1 bash "$SCRIPT" "$WORK/empty"
check "a missing folder exits 2" exits 2 bash "$SCRIPT" "$WORK/nope"
check "no argument exits 2" exits 2 bash "$SCRIPT"

if [ "$fails" -eq 0 ]; then echo "all checksum checks passed"; else echo "$fails checksum check(s) failed"; exit 1; fi
