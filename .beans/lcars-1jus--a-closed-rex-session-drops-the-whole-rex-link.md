---
# lcars-1jus
title: A closed Rex session drops the whole Rex link
status: completed
type: bug
priority: normal
created_at: 2026-12-07T18:53:41Z
updated_at: 2026-12-07T18:56:33Z
---

When a Rex session closes while Ops reads it, rex do exits 3 with 'session target "session:…" not found'. Ops treats a vanished session as None only when the error contains not_found, so the error propagates and the whole Rex Ops session disconnects: every Rex key goes offline until the reconnect. Seen in the Ops log on 2026-12-06 and 2026-12-07.

- [x] Treat the not-found error text as a vanished session
- [x] Test shown failing without the fix

## Summary of Changes

`snapshot` treats both `not_found` and `session target "…" not found` as a vanished Rex session, so a closed session drops out alone instead of disconnecting the whole Rex link. The new test fails when the new match is removed.
