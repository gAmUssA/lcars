---
# lcars-et7d
title: SHA256SUMS lists release/ paths, so shasum -c fails
status: todo
type: bug
created_at: 2026-12-04T23:07:36Z
updated_at: 2026-12-04T23:07:36Z
---

release.yml runs `shasum -a 256 release/* > release/SHA256SUMS`, so every line names release/<asset>. The README's `shasum -a 256 -c SHA256SUMS` in a download folder then fails with 'No such file' for all four assets (seen on v0.1.1 and v0.1.2). Fix: `(cd release && shasum -a 256 * > SHA256SUMS)` in a CI-scoped PR.
