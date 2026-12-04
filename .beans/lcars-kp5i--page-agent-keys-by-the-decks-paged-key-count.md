---
# lcars-kp5i
title: Page agent keys by the deck's paged key count
status: completed
type: bug
priority: normal
created_at: 2026-10-24T16:24:08Z
updated_at: 2026-12-04T23:00:01Z
---

The Plus LCARS page always paged agents 8 at a time (PAGE_SIZE). Freeing one key for a Rooms (Previous Page) key would hide every 8th agent. Page by the highest paged slot on the deck plus one, like wallSizeOf does for the wall.

- [x] store pages by a settable page size
- [x] inbox key derives the paged size from placed keys
- [x] scroll dial page count uses it
- [x] tests
- [x] release (ships in 0.1.2)

## Summary of Changes

Inbox Keys and the Scroll Dial page by the deck's paged key count (highest paged slot plus one) instead of a fixed 8 (PR #4); released in 0.1.2.
