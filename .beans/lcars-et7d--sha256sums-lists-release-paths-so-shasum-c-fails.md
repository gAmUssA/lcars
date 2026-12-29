---
# lcars-et7d
title: SHA256SUMS lists release/ paths, so shasum -c fails
status: completed
type: bug
priority: normal
created_at: 2026-12-04T23:07:36Z
updated_at: 2026-12-29T06:06:24Z
---

release.yml runs `shasum -a 256 release/* > release/SHA256SUMS`, so every line names release/<asset>. The README's `shasum -a 256 -c SHA256SUMS` in a download folder then fails with 'No such file' for all four assets (seen on v0.1.1 and v0.1.2). Fix: `(cd release && shasum -a 256 * > SHA256SUMS)` in a CI-scoped PR.

## Summary of Changes: scripts/write-checksums.sh writes the file from inside the folder and release.yml calls it. A harness verifies a copied download folder.
