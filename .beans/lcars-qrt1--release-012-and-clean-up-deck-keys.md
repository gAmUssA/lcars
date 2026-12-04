---
# lcars-qrt1
title: Release 0.1.2 and clean up deck keys
status: in-progress
type: task
priority: normal
created_at: 2026-12-04T22:59:01Z
updated_at: 2026-12-04T23:00:01Z
---

Cut v0.1.2 (Rex source, session hierarchy, done clearing, paging fix, dependency bumps). Deck cleanup: local Herdr on Studio is retired, so drop the studio session and the local Attach keys.

- [x] bump Cargo.toml/lock, package.json/lock, manifest 0.1.2.0
- [x] date the CHANGELOG section
- [x] README deck layouts without local Herdr attach
- [x] check-versions + make test
- [ ] PR merged, tag v0.1.2, Release workflow green, assets match SHA256SUMS
- [ ] install Ops + plugin from main
- [ ] ops.toml: drop studio (backup)
- [ ] deck: Attach local -> Session Keys on XL and MK.2, Plus dial renamed Session Dial
