---
# lcars-lolo
title: Audit LCARS, trim redundant tests and shorten CI
status: in-progress
type: task
priority: normal
created_at: 2026-12-29T05:42:15Z
updated_at: 2026-12-29T06:59:00Z
---

Review the full source and tests with an independent challenge pass. Keep product findings report-only. Deliver test cleanup and any measured CI improvement in one PR.

- [x] Catalog failure patterns and review every source file and test
- [x] Benchmark ten full runs and measure hosted CI
- [x] Check the last 30 days of PR failures and local runs for regression coverage
- [x] Challenge, deduplicate and report findings before editing code
- [x] Classify all tests and remove or trim only redundant coverage
- [ ] Repeat measurements and verify checks on the PR
