---
# lcars-a9d1
title: Name a remote Rex server's machine without Rex's -rex suffix
status: completed
type: task
created_at: 2026-12-07T19:21:23Z
updated_at: 2026-12-07T19:21:23Z
---

Rex names its tailnet node <machine>-rex, so a remote Rex Session Key read MINI-R / DS9-RE. server_label drops a trailing -rex from an address's first host label; a rex hosts label is kept as given.

- [x] Strip -rex from addresses only
- [x] Test shown failing without the fix
- [x] README and CHANGELOG

## Summary of Changes

server_label strips -rex from an address's first host label (not from a bare rex hosts label, and never to an empty name). Tests updated and extended; two fail with the strip removed. README describes the corner name; CHANGELOG Unreleased entry.
