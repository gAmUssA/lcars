#!/usr/bin/env bash
# Harness for scripts/deck-layout.mjs: node's own test runner on fixture profiles.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
command -v node >/dev/null || { echo "test_deck_layout.sh: node 20+ is required" >&2; exit 1; }
node --test --test-reporter=spec "$HERE/deck-layout.test.mjs"
