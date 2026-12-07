---
# lcars-6m3l
title: Rex tests flake with Text file busy on Linux CI
status: completed
type: bug
created_at: 2026-12-07T19:41:51Z
updated_at: 2026-12-07T19:41:51Z
---

CI run 47901951836 failed rex::cli::tests::a_failed_select_still_focuses_the_block_but_fails_without_one with 'cannot run /tmp/ops-fake-rex-…/rex (Text file busy (os error 26))'. Tests write a fake rex script and run it at once; a parallel test thread that forks while the script is still open for writing keeps it busy until its child execs.

- [x] Shared installer probes the script until it runs
- [x] All Rex fake scripts use it
- [x] CI green on Linux

## Summary of Changes

crate::rex::install_fake_script writes the script with a guard line, chmods it, and runs it with OPS_FAKE_PROBE=1 until exec stops failing with ETXTBSY (bounded attempts). cli.rs and client.rs tests use it. macOS does not raise ETXTBSY here, so the proof is the Linux CI run.
