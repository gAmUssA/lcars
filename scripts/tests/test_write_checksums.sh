#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCRIPT="$HERE/../write-checksums.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

check() {
  local name="$1"
  shift
  if ! "$@"; then echo "FAIL $name" >&2; exit 1; fi
  echo "ok   $name"
}

exits() {
  local want="$1" got=0
  shift
  bash "$SCRIPT" "$@" >/dev/null 2>&1 || got=$?
  [ "$got" -eq "$want" ]
}

assets() {
  local names
  names="$(awk '
    NF != 2 || length($1) != 64 || $1 !~ /^[0-9a-f]+$/ { exit 1 }
    { print $2 }
  ' "$1/SHA256SUMS" | LC_ALL=C sort)" || return 1
  [[ "$names" == $'install.sh\nops-v1.2.3-macos-arm64' ]]
}

verifies() { (cd "$1" && shasum --strict -a 256 -c SHA256SUMS >/dev/null); }

release="$work/release"
mkdir "$release" "$work/empty"
echo binary > "$release/ops-v1.2.3-macos-arm64"
echo script > "$release/install.sh"

check "writes checksums" exits 0 "$release"
check "lists both assets by bare name" assets "$release"
cp -R "$release" "$work/download"
check "verifies in a download folder" verifies "$work/download"

echo updated > "$release/install.sh"
check "second run exits 0" exits 0 "$release"
check "second run still lists only the two assets" assets "$release"
check "regenerated checksums verify the updated installer" verifies "$release"
check "an empty folder exits 1" exits 1 "$work/empty"
check "a missing folder exits 2" exits 2 "$work/nope"
check "no argument exits 2" exits 2
