---
# lcars-3jjz
title: Clear Rex done once seen or after 12h
status: completed
type: bug
priority: normal
created_at: 2026-11-28T21:01:14Z
updated_at: 2026-11-28T21:05:47Z
---

Rex keeps a `done` program-status record until the agent reports again (usually the next prompt). Ops showed it as done, so finished agents sat right after blocked ones at the top of the wall for days (one from 2026-11-18 on 2026-11-28). Herdr clears done once the pane is seen; Rex has no seen state Ops can read.

Decision (operator, 2026-11-28): a Rex done shows as idle once any of these happen:

## Checklist

- [x] The deck focuses the pane (tap or banner click)
- [x] Focus moves onto the pane inside Rex after the done report
- [x] The done report is older than 12 hours (re-published without waiting for an event)
- [x] Fix docs/rex-api.md, which claimed Rex clears done itself; README, ADR note, CHANGELOG
- [x] Install on the Studio and check the old done agents dropped below working ones

## Summary of Changes

- Rex state keeps a per-block seen marker keyed by the done report's `updated_at`; a done reads as idle once seen or 12 hours old, and a newer done shows again.
- Seen comes from a deck focus (relay → Rex client channel) or from focus moving onto the block inside Rex (snapshot comparison).
- The client wakes at the next expiry, so the deck updates without a Rex event; the clock is injectable for tests.
- Tests: RFC 3339 parser, expiry and wake time, deck focus, Rex focus moves, client channel; the four behaviour tests fail with the rule disabled.
- Live on the Studio: done reports from 10 and 4 days ago now read idle; ones from 2 hours and 4 minutes ago still read done.
- docs/rex-api.md corrected (Rex does not clear done itself); README and CHANGELOG updated.
