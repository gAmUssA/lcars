---
# lcars-qrt1
title: Release 0.1.2 and clean up deck keys
status: completed
type: task
priority: normal
created_at: 2026-12-04T22:59:01Z
updated_at: 2026-12-04T23:08:50Z
---

Cut v0.1.2 (Rex source, session hierarchy, done clearing, paging fix, dependency bumps). Deck cleanup: local Herdr on Studio is retired, so drop the studio session and the local Attach keys.

- [x] bump Cargo.toml/lock, package.json/lock, manifest 0.1.2.0
- [x] date the CHANGELOG section
- [x] README deck layouts without local Herdr attach
- [x] check-versions + make test
- [x] PR merged, tag v0.1.2, Release workflow green, assets match SHA256SUMS
- [x] install Ops + plugin from main
- [x] ops.toml: drop studio (backup)
- [x] deck: Attach local -> Session Keys on XL and MK.2, Plus dial renamed Session Dial

## Summary of Changes

Released v0.1.2 (PR #19, Release run 47443468460 green). The assets match SHA256SUMS once the release/ prefix is stripped; that prefix is filed as lcars-et7d. Ops and the plugin were rebuilt from main and installed. The launchd job had to be reloaded because kickstart refused the new binary with EX_CONFIG. ops.toml drops the retired studio Herdr session. On the deck, the local Herdr Attach keys became Session Keys (XL slot 4, MK.2 slot 3), and the Plus dial is now named Session Dial.
