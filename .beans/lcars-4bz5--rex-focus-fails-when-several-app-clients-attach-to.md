---
# lcars-4bz5
title: Rex focus fails when several app clients attach to the server
status: completed
type: bug
priority: normal
created_at: 2026-12-07T18:53:41Z
updated_at: 2026-12-07T18:56:33Z
---

Tapping a Rex agent key fails with 'client target default is ambiguous: multiple app clients are connected' once a second Rex.app (another machine, over the tailnet) attaches to this machine's Rex server. Ops runs session.select without -C. Fix: on a local server pick the app client connected over unix (this machine's Rex.app) and pass -C; when there is not exactly one, warn and still focus the block.

- [x] Pick the local app client for session.select
- [x] Degrade to block focus when no single client matches
- [x] Test shown failing without the fix
- [x] Live check against a throwaway Rex session

## Summary of Changes

On this machine's Rex server, `focus` reads `rex client ls --json` and sends `session.select` with `-C` to the one connected app client on the unix socket. With no such client it skips the select and focuses the block; a failed select with a block now logs and still focuses, locally as well as remotely. Tests cover the client choice and the argv; with `-C` removed, two fail. Live: a second Ops from the branch tapped a blocked throwaway Rex session on Studio's server, which had Studio's and Mini's Rex.app attached; it returned ok with no warnings, where the installed Ops failed with `client target default is ambiguous`. Remote servers still select without `-C` (lcars-l2k8).
