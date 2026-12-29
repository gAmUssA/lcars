# LCARS

Stream Deck console for coding agents. Read `docs/HANDOFF.md` before changing architecture; `docs/herdr-api.md` records what the Herdr socket actually does, `docs/rex-api.md` what Rex does.

## Naming

- Project and Stream Deck plugin: LCARS. Repo layout: `packages/ops`, `packages/plugin`, `packages/skill`.
- Rust daemon: Ops. Binary `ops`, config `~/.config/ops/ops.toml`, launchd label `io.gamov.lcars.ops`, state dir `~/.local/state/ops` (bearer token lives there).
- Long-press unblock/approve action: Conn.
- Herdr's words, everywhere (code, API, config, docs, deck): a **machine** is a computer (SSH alias in config: `machine`); a **session** is one Herdr server with its own socket (`default` or `herdr --session NAME`); a session has **workspaces**, a workspace has **panes**, a pane may run an **agent**. Never "host" for a session, never "session" for a pane. For Rex, an Ops session is the whole Rex server and Rex's own "session" is an LCARS workspace; say "Rex session" when you mean Rex's.
- Machines in docs and config: Studio (Mac Studio, the deck's machine), Mini (Mac Mini), Laptop (MacBook, travel), Arch Linux Mini (deferred). All on Tailscale MagicDNS. Real machine names, usernames and Tailscale IPs stay out of the repo.

## Components

- Ops: Rust, built on kcosr's `herdr-compat` crate pinned by git revision (baseline Herdr 0.9.3; verified against 0.9.4 and 0.9.0, protocol 22). Cargo workspace in `packages/ops`.
- Plugin: Node 20+/TypeScript, `@elgato/streamdeck` v3, fork of timvdhoorn/stream-deck-herdr-plugin. Thin: paint keys, forward presses to Ops over HTTP + WebSocket with the token from `~/.local/state/ops/token`.
- Skill: `packages/skill/lcars`, symlinked into `~/.claude/skills` by `make install-skill`.
- Deck layouts: `~/.config/ops/decks.json`, applied by `scripts/deck-layout.mjs` (ADR 0006). It writes only LCARS keys on pages named LCARS.
- Agent sources: Herdr (every machine runs it) and Rex (`source = "rex"`, ADR 0004; another machine's Rex server by `server`, ADR 0005). No other agent discovery path.

## Herdr rules

- Herdr sockets are server-scoped: one socket per session. Ops holds one connection per `[[sessions]]` entry and merges the streams itself. It does not discover sessions; a new named session needs its own entry.
- Subscribe to events (`events.subscribe`; `pane.agent_status_changed` needs a `pane_id` per pane). Never poll the CLI or socket for state.
- One request per connection except the subscription; follow-up reads (`pane.get`, `agent.get`, `agent.read`) run off the event loop.
- Ops never re-implements what Herdr CLI or the forked plugin already does. It normalises, merges, and relays actions only.
- Two exceptions, both outside Herdr's domain (ADR 0002): Ops raises desktop banners (`[banners]`) and reveals the iTerm session hosting a local Herdr client after `focus`. `/healthz` carries `X-Ops-Banners: on` while banners are on, and herdr-notify defers to it.
- Confirm CLI verbs and socket schema from `herdr --help` and `docs/herdr-api.md`, not from memory. Recorded frames in `docs/fixtures/` are the Ops test fixtures.

## Rex rules

- One `[[sessions]] source = "rex"` entry is one whole Rex server, this machine's or, with `server`, another machine's over Rex's own tailnet serving (`rex -S`, ADR 0005): Rex sessions are workspaces, windows are tabs, terminal blocks are panes.
- State comes from each block's root OSC 7501 program status record, through `rex events --all --json` and one Lua snapshot per Rex session. Never poll.
- Confirm Rex commands from `rex <command> --help`, `rex api describe` and `docs/rex-api.md`. Re-record `docs/fixtures/rex-*` in a throwaway Rex session, never from the operator's sessions.

## Input rules

- Conn (unblock/approve) is long-press only. Short tap only focuses the pane. Ops relays confirming keys only to a `blocked` pane.
- Claude Code-only controls (effort dial, usage rings) sit behind a capability flag.

## Hard constraints

- No cloud relay. No telemetry. No push to phone.
- No tmux state scraping. tmux is for Attach keys and last-resort `send-keys` only.
- Herdr on another machine: SSH over Tailscale only, riding a ControlMaster the user opens. No port forwarding beyond the socket forward, no relay, no passphrase-less keys.
- Rex on another machine: only Rex's tailnet serving with Tailscale identity (`rex -S`, ADR 0005). Never anonymous TCP (`--allow-anonymous`), and Ops never changes a Rex server's settings.
- Terminals are iTerm2 and Rex. Do not add others.
- Ops never starts a Rex server (`--autostart=false` on every `rex` call) and never puts text for a Rex terminal on a command line.
- Ops listens on loopback and requires the bearer token on every endpoint but `/healthz`.

## Ask first

- Before writing to `~/.claude/settings.json`.
- Before loading a launchd agent (`make start`) or any machine-level install (`brew`, `npm -g`, `cargo install`).
- SSH aliases and hostnames: ask, never guess. Never edit `~/.ssh/config` or other dotfiles.
- Before rewriting git history or making the repo public.

## Workflow

- Track work as beans (`.beans/`, prefix `lcars-`); one bean per task, committed with its code.
- Commit messages: imperative subject, body says why, no AI attribution trailers.
- Tests before handoff: `make test` (Rust, TypeScript, shell harnesses, version check). CI must be green after every push.
- Release: bump `packages/ops/Cargo.toml`, `packages/plugin/package.json` (+ lockfile via `npm version`), the manifest `Version` (`X.Y.Z.0`) and add a dated `## X.Y.Z` heading to `CHANGELOG.md`; `scripts/check-versions.sh vX.Y.Z` must pass; tag `vX.Y.Z` and watch the Release workflow, then verify the assets against `SHA256SUMS`.
