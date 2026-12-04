---
# lcars-l2k8
title: 'Remote Rex: read Studio''s Rex agents from a deck on another Mac'
status: in-progress
type: feature
priority: normal
created_at: 2026-12-04T23:13:05Z
updated_at: 2026-12-04T23:23:38Z
---

Herdr on Studio is retired (2026-12-04), so Studio's agents live only in Rex. Ops reads Rex only on its own machine (ADR 0004). A deck on the MacBook while travelling therefore shows DS9's Herdr agents and none of Studio's.

## Goal
A `source = "rex"` session can point at Rex on another machine. Its agents, focus, prompt and Conn then work from a deck that is not on that machine.

## Options to weigh (needs an ADR superseding or extending 0004)
1. **Rex's own remote hosts.** `rex hosts` keeps labelled servers, and `rex -S <label> ...` talks to one. Ops would pass `-S` on every call (`events`, `do`, `send`, `focus`, `capture`). Open questions:
   - What transport and auth does a Rex host use (TCP address with a port?), and does that fit AGENTS.md's "SSH over Tailscale only, no port forwarding beyond the socket forward"?
   - Does `rex events --all --json` stream over `-S`?
2. **SSH, as Ops does for Herdr.** Run the `rex` CLI on the remote machine over the user's ControlMaster (`ssh <machine> rex ...`), or forward the remote `server.sock`. This keeps the SSH-only constraint. Open questions:
   - Does the forwarded socket work with a local CLI?
   - Text for a Rex terminal must go over stdin, never on a command line.

## Constraints
- Ops never starts a Rex server: `--autostart=false` on every call, local or remote.
- Focus on a remote Rex session can't raise the app on the deck's Mac. Decide what a tap does (focus remotely only? open the Rex app's host view?).
- Rex fixtures are recorded in a throwaway Rex session only.

## Checklist
- [x] confirm the `rex -S` transport and auth from `rex hosts --help` and the Rex docs; record them in docs/rex-api.md
- [x] choose the transport; write the ADR (operator chose Rex `-S`; ADR 0005)
- [x] config: `server` on a rex session (validation, example config)
- [x] RexCli runs remotely; tests with the fake rex script
- [x] decide tap/focus behaviour for a remote Rex (select best-effort, block focus, raise local Rex.app)
- [ ] live check from the MacBook deck against Studio's Rex

## Progress

2026-12-04: Studio ran a second Ops against its own Rex tailnet endpoint. It saw the same 19 agents and 15 workspaces as the local Ops. A throwaway probe agent was blocked, focused (revealed, Rex frontmost) and prompted over -S. Still open: the live check from a deck on the MacBook, and which app client a remote select reaches when the MacBook's Rex.app is attached to Studio.
