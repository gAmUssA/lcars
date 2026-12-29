#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCRIPT="$HERE/../check-versions.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/packages/ops" "$root/packages/plugin/io.gamov.lcars.sdPlugin"

check() { # name, expected exit, cargo, npm, manifest, changelog, optional tag
  local name="$1" want="$2" rc=0 out ok=false
  printf '[workspace.package]\nversion = "%s"\n' "$3" > "$root/packages/ops/Cargo.toml"
  printf '{"version": "%s"}\n' "$4" > "$root/packages/plugin/package.json"
  printf '{"Version": "%s.0"}\n' "$5" > "$root/packages/plugin/io.gamov.lcars.sdPlugin/manifest.json"
  printf '# Changelog\n\n## %s — 2026-10-19\n' "$6" > "$root/CHANGELOG.md"

  shift 6
  out=$(LCARS_ROOT="$root" bash "$SCRIPT" "$@" 2>"$root/err") || rc=$?
  if [ "$want" -eq 0 ]; then ok=true; fi
  if [[ "$rc" -ne "$want" || "$out" != *"\"ok\":$ok"* ]]; then
    echo "FAIL $name (exit $rc): $out" >&2
    cat "$root/err" >&2
    exit 1
  fi
  echo "ok   $name"
}

check "accepts an untagged tree"  0 0.1.1 0.1.1 0.1.1 0.1.1
check "accepts matching versions" 0 0.1.1 0.1.1 0.1.1 0.1.1 v0.1.1
check "rejects a tag mismatch"    1 0.1.1 0.1.1 0.1.1 0.1.1 v0.2.0
check "rejects Cargo drift"       1 0.2.0 0.1.1 0.1.1 0.1.1
check "rejects npm drift"         1 0.1.1 0.2.0 0.1.1 0.1.1
check "rejects manifest drift"    1 0.1.1 0.1.1 0.2.0 0.1.1
check "rejects changelog drift"   1 0.1.1 0.1.1 0.1.1 0.2.0
