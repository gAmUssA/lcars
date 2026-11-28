---
# lcars-3jjz
title: Clear Rex done once seen or after 12h
status: in-progress
type: bug
priority: normal
created_at: 2026-11-28T21:01:14Z
updated_at: 2026-11-28T21:01:19Z
---

Rex keeps a `done` program-status record until the agent reports again (usually the next prompt). Ops showed it as done, so finished agents sat right after blocked ones at the top of the wall for days (one from 2026-11-18 on 2026-11-28). Herdr clears done once the pane is seen; Rex has no seen state Ops can read.

Decision (operator, 2026-11-28): a Rex done shows as idle once any of these happen:

## Checklist

- [x] The deck focuses the pane (tap or banner click)
- [x] Focus moves onto the pane inside Rex after the done report
- [x] The done report is older than 12 hours (re-published without waiting for an event)
- [x] Fix docs/rex-api.md, which claimed Rex clears done itself; README, ADR note, CHANGELOG
- [ ] Install on the Studio and check the old done agents dropped below working ones
