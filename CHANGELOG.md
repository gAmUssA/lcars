# Changelog

## Unreleased

- Deck layouts from a file. `make deck-export` writes the LCARS keys of every deck to `~/.config/ops/decks.json`, `make deck-diff` shows what differs, and `make deck` applies the file with a backup. Your own pages and other plugins' keys are never touched.
- One sound per event when Ops banners are on. The banner plays it and the deck's bell skips blocked and done agents; `[banners] sound = false` gives the sound back to the bell. The fleet view carries `banner_sound` for this (still api 2).

## 0.1.3 — 2026-12-29

- Dependencies: ws 8.23.4 and @elgato/streamdeck 3.0.9 fix memory-exhaustion advisories in the plugin. Also tokio 1.54.2, serde 1.0.230, serde_json 1.0.157, tracing 0.1.45, tracing-subscriber 0.3.24, rollup 4.66.0.
- `SHA256SUMS` in a release names the assets without a folder, so `shasum -a 256 -c SHA256SUMS` works where you downloaded them. It listed `release/<asset>` before and failed on every file.
- Codex keys show the OpenAI knot, as Rex does, instead of the cloud-shaped Codex mark.
- A Workspace Key for a Rex session no longer brings iTerm2 up over Rex. Ops showed the Rex session in Rex.app, then the plugin raised iTerm2 on top as it does for Herdr. `focus_workspace` now answers `revealed` like `focus`, and the key raises iTerm2 only when Ops did not show the workspace itself.
- A remote Rex server's Session Key names the machine without the `-rex` Rex gives its tailnet node: `https://mini-rex.<tailnet>.ts.net` shows `MINI`, not `MINI-R`. A `rex hosts` label still shows as given.
- A tap on a Rex agent works again when another Mac's Rex.app is attached to this machine's Rex server. Rex then has two app clients and refused `session.select` as ambiguous, so the key did nothing. Ops now sends the select to this machine's Rex.app (`-C`, the app client on the unix socket), and with none it still focuses the pane.
- Closing a Rex session no longer takes every Rex agent off the deck. Rex reports a vanished session as `session target "…" not found`, which Ops did not recognise, so it dropped and reconnected the whole Rex link.
- Rex on another machine reaches the deck (ADR 0005). A `source = "rex"` session takes `server`, the other machine's Rex tailnet endpoint (or a `rex hosts` label), and Ops passes `rex -S <server>` on every call. A travelling deck can now see Studio's Rex agents. Auth is Rex's own Tailscale identity, not SSH; AGENTS.md's SSH-only rule now applies to Herdr, and Rex stays off anonymous TCP. The Session Key names the remote machine instead of `REX`. A tap on a remote pane still focuses the pane when the remote server's app client can't be chosen.

## 0.1.2 — 2026-12-04

- Deck pages without local Herdr: on the MK.2 travel page and the XL a Session Key takes the slot of the local Herdr Attach key, so the MK.2 shows four sessions and the XL has room for a fifth.
- Dependencies: anyhow 1.0.105, toml 1.2.3.
- Rex agents no longer stay `done` for days. Rex keeps a done record until the agent reports again, so finished agents led the wall right after blocked ones. Ops now shows a Rex done as idle once the deck focuses the pane (key tap or banner click), once focus moves onto it inside Rex, or 12 hours after the report; a later done shows again. `docs/rex-api.md` no longer claims Rex clears done itself.
- Agents running in Rex reach the deck (ADR 0004). `[[sessions]] source = "rex"` makes this machine's Rex server one session: Rex sessions are workspaces, terminals are panes, and each agent's state is its OSC 7501 program status (`error` shows as done). Ops follows `rex events --all --json`, never starts a Rex server, sends prompts over stdin, and on a tap selects the pane in Rex and raises the app. Scrolling a Rex pane is refused. Sessions carry a `source` field (`herdr` or `rex`); the Session Key tags a Rex server `REX`. AGENTS.md now names Herdr and Rex as the agent sources and iTerm2 and Rex as the terminals; `docs/rex-api.md` records what Rex does.
- Paged Inbox Keys page by how many the deck has (highest paged slot plus one) instead of a fixed 8, so a Plus page that gives a key to something else still shows every agent; the Scroll Dial counts pages the same way.
- Herdr's names end to end (ADR 0003): Ops "hosts" are Herdr sessions and Ops "sessions" are panes. `ops.toml` takes `[[sessions]]` with `machine` (SSH alias) and `socket`; old `[[hosts]]`, `ssh` and `remote_socket` keys still work and log a warning. **Breaking:** the plugin API is `FleetView` api 2 on `GET /fleet` and `/fleet/ws` (was `/sessions` and `/ws`), action bodies name `pane`; install Ops and the plugin from the same release.
- Session Key: one Herdr session per key, coloured by its worst agent, machine in the corner. Tap filters the agent wall and the Workspace Keys to the session; long press turns the wall page. A Workspace Key press now also narrows the agents to that workspace. Blocked agents outside a filter stay on the wall, first.
- The agent wall follows the filter and pages by each deck's wall size (it showed only the first 16 agents before). The Plus fleet bar and the Session Dial (formerly Machine Dial, same action id) set the same filter.
- XL page reorganised top-down: Session and Workspace Keys on row 1, a 14-key wall on rows 2–3; three Session Keys on the MK.2 travel page.
- Named Herdr sessions documented: each is its own server and socket and needs its own `[[sessions]]` entry (`docs/herdr-api.md`).
- Ops desktop banners (`[banners]` in `ops.toml`, off by default): one `alerter` banner when an agent on any host blocks or finishes a turn you were not watching; a click focuses the pane and reveals its iTerm session. While on, `/healthz` sends `X-Ops-Banners: on` and herdr-notify stays silent, so each event rings once. ADR 0002.
- `focus` reveals the iTerm session showing a local host's Herdr client (`iterm2:reveal`, no Automation consent) and returns `revealed`; the plugin raises iTerm with osascript only when Ops could not.

## 0.1.1 — 2026-10-19

- One version everywhere: Ops crate, plugin package and Stream Deck manifest (previously `0.4.0.0`) now carry the release number; `scripts/check-versions.sh` enforces it in `make test` and the release workflow refuses a tag that disagrees.
- Agent rules moved to `AGENTS.md` (`CLAUDE.md` imports it) and updated: Herdr 0.9.4 observed, token-protected Ops API, release steps.
- README refreshed: install from a GitHub Release, supported-agent table, 15-key MK.2, Conn and the blocked question documented where the Inbox Key is; stale "does nothing yet" and "milestone 7" notes removed.
- `lcars` skill: Ops calls need the bearer token, Workspace Key action listed, MK.2 model id for streamdeck-mcp.

## 0.1.0 — 2026-10-19

First working console: Ops daemon plus Stream Deck plugin, running on a Stream Deck +, an XL and a 15-key MK.2.

### Ops (Rust daemon)

- One Herdr socket connection per host, local or forwarded over a user-opened SSH ControlMaster; protocol 22 checked on every connect.
- Event-driven: `events.subscribe` per pane with a fresh snapshot after every re-subscribe; follow-up reads for titles, completion sequence and blocked prompts run off the event loop; a 30 s health ping catches a stalled forward.
- Merged `FleetView` (hosts, sessions, workspaces) over loopback `GET /sessions` and a WebSocket that delivers every change; bearer token in a 0600 file, loopback-only by default.
- Action relay: focus, scroll, prompt, send_keys (confirming keys only to blocked panes), focus_workspace; actions on a disconnected host are refused.
- `done` derived from Herdr's `completion_seq` for unfocused finished turns; cleared when the pane is focused.
- Install script, launchd template, Makefile targets; `make install` never loads the agent by itself.

### Plugin (Stream Deck)

- Inbox Key: one agent pane per key, paged (Plus) or wall (XL) layout, agent logo, state colour, host tag, title or the blocked agent's question; short tap focuses, long press (Conn) confirms a blocked dialog.
- Four Plus dials sharing one touch-strip scene: page, host filter, Claude effort level, pane scroll; fleet bar and inbox ticker views.
- Workspace Key, Attach (herdr / mosh / tmux), Stop All with two-press confirm, Dictate, Mute Bell.
- Done ping: key blink plus system sound on blocked and finished turns, with a per-host baseline so reconnects stay quiet.

### Tooling

- CI on Ubuntu and macOS with the installer dry run and both artifacts; release workflow on `v*` tags; Dependabot.
- Deck pages authored through streamdeck-mcp's profile manager; the `lcars` Claude Code skill documents the recipe.
- Recorded Herdr fixtures (synthetic and real Claude Code flows) drive the tests; an adversarial Grok review and its verification live in `docs/reviews/`.
