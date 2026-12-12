---
# lcars-u94y
title: Workspace Key raises iTerm2 over Rex
status: completed
type: bug
priority: normal
created_at: 2026-12-12T03:38:50Z
updated_at: 2026-12-12T03:40:12Z
---

Tapping a Workspace Key for a Rex session brings iTerm2 to the front: Ops shows the Rex session and raises Rex.app, then the plugin raises iTerm2 on top (workspace-key.ts always calls terminal.activate).

- [x] Ops focus_workspace reports revealed (true for Rex, false for Herdr)
- [x] Plugin focusWorkspace returns revealed; Workspace Key skips the raise when true
- [x] Tests shown failing without the fix
- [x] CHANGELOG

## Summary of Changes

Ops's `focus_workspace` returns `revealed` (true for Rex, which Ops shows in Rex.app; false for Herdr). The plugin's `focusWorkspace` returns it and the Workspace Key raises iTerm2 only when false. Tests: a Workspace Key test for both answers, an ops/actions test, and the Herdr server test asserting `revealed: false`; 2 plugin tests and 1 Rust test fail with the fix reverted.
