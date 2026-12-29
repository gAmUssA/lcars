---
# lcars-lolo
title: Audit LCARS, trim redundant tests and shorten CI
status: completed
type: task
priority: normal
created_at: 2026-12-29T05:42:15Z
updated_at: 2026-12-29T07:10:45Z
---

Review the full source and tests with an independent challenge pass. Keep product findings report-only. Deliver test cleanup and any measured CI improvement in one PR.

- [x] Catalog failure patterns and review every source file and test
- [x] Benchmark ten full runs and measure hosted CI
- [x] Check the last 30 days of PR failures and local runs for regression coverage
- [x] Challenge, deduplicate and report findings before editing code
- [x] Classify all tests and remove or trim only redundant coverage
- [x] Repeat measurements and verify checks on the PR

## Summary of Changes

Reviewed 268 checks and retained all nine with historical regression evidence. Removed three duplicates and one retired-route check, folded overlapping assertions and repaired the version harness exit status. The revised suite caught 65 targeted faults, up from 28. Ten local runs passed on each revision.

The test-only PR run still took 150 seconds. Run packaging alongside Linux checks because the two jobs use independent checkouts. Keep release publishing unchanged. See PR #38 for timings, verification and trade-offs.
