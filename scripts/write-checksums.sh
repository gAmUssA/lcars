#!/usr/bin/env bash
# Writes DIR/SHA256SUMS for every file in DIR, listed by bare name so
# `shasum -a 256 -c SHA256SUMS` works in the folder the assets were downloaded to.
# usage: write-checksums.sh DIR
# stdout: the checksum lines. Exit 1 when DIR has no files, 2 on misuse.
set -euo pipefail

if [ "$#" -ne 1 ] || [ ! -d "$1" ]; then
  echo "usage: write-checksums.sh DIR (an existing folder of release assets)" >&2
  exit 2
fi
cd "$1"

files=()
for f in *; do
  if [ -f "$f" ] && [ "$f" != SHA256SUMS ]; then files+=("$f"); fi
done
if [ "${#files[@]}" -eq 0 ]; then
  echo "write-checksums: no files in $1 — stage the release assets first" >&2
  exit 1
fi

sums=$(shasum -a 256 -- "${files[@]}")
printf '%s\n' "$sums" | tee SHA256SUMS
