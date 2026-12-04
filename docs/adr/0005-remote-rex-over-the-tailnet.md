# 0005 — Remote Rex over the tailnet

- Status: accepted
- Date: 2026-12-04

## Context

ADR 0004 made this machine's Rex server an agent source and left remote Rex servers uncovered. Herdr on Studio is now retired: Studio's agents run only in Rex. A deck on another Mac (the Laptop, when travelling) has no way to see them, because Ops reads Rex only through the local `rex` CLI.

AGENTS.md's hard constraints say SSH over Tailscale only, riding a ControlMaster the user opens. Rex has its own remote path. A Rex server can serve its API on the tailnet (`rex server tailscale on`; `rex server status` prints the `https://<node>.<tailnet>.ts.net` endpoint). Callers are admitted by Tailscale identity, the node owner by default. Every `rex` command reaches another server with `-S <address or rex hosts label>`. Observed on Studio, 2026-12-04, against its own tailnet endpoint: `whoami`, `ls`, `api call`, the snapshot Lua (`do -s -e`), `events --all --json`, `send` over stdin, `send-key`, `capture`, `focus` and `do session.select` all work over `-S`. Details are in `docs/rex-api.md`.

Options considered:

1. **Rex's own `-S` over the tailnet (chosen by the operator).** One extra argument on every call, and no process on the remote side beyond the Rex server already running. Auth is Rex's: Tailscale identity, no SSH keys.
2. **SSH, like Herdr.** Run `rex` on the remote machine through the ControlMaster, or forward its `server.sock`. This keeps the SSH-only rule, but it costs an SSH round trip per call, needs a remote `rex` path, and the event stream would ride a long-lived SSH command.

## Decision

- A `source = "rex"` session takes an optional `server`: a `rex -S` address (preferred: the server's tailnet `https://` endpoint) or a `rex hosts` label. Ops passes `-S <server>` on every call, after `--autostart=false`. Absent `server` means this machine's Rex server, as before. `server` on a Herdr session is a config error.
- A remote Rex session is not local. The API's `machine` is the server's short name: a label as is, an address's first host-name label, or an IP whole. The Session Key shows it in the corner instead of `REX`.
- Focus on a remote server selects the Rex session in the server's app client, focuses the block and raises Rex.app on this Mac. When the select fails because the remote server has no app client, or several, Ops logs a warning and still focuses the block. Focus reports the pane as revealed, so the plugin never raises iTerm for it.
- AGENTS.md's SSH-only constraint applies to Herdr. Rex reaches other machines only through Rex's tailnet serving with Tailscale identity. Ops never asks for `--allow-anonymous` or a plain TCP listener, and never changes a Rex server's settings.

## Consequences

- Easier: a travelling deck sees Studio's Rex agents with one config entry, as long as Studio's Rex server is serving on the tailnet.
- Harder:
  - The remote path depends on Rex's tailnet serving, a preview feature, and on the remote server being up. Ops cannot start it (`--autostart=false` still holds).
  - Which app client a remote select reaches, when the deck's Mac also has Rex.app attached to that server, is unverified until a deck on a second Mac tries it.
  - A label depends on the Rex home being reachable, so docs recommend the address.
- Later work must honor:
  - Rex text still goes over stdin.
  - No Rex call runs without `--autostart=false`.
  - Remote Rex stays on Tailscale identity, never anonymous TCP.
- Amends AGENTS.md's "SSH over Tailscale only" hard constraint for Rex; ADR 0004 otherwise stands.
