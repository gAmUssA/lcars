# LCARS

Stream Deck console for coding agents, backed by [Herdr](https://herdr.dev) and [Rex](https://www.superlogical.com/rex). The full design, decisions and build plan live in [docs/HANDOFF.md](docs/HANDOFF.md). Agent rules for this repo are in [AGENTS.md](AGENTS.md) (`CLAUDE.md` imports it). Changes per release: [CHANGELOG.md](CHANGELOG.md).

| Package | What | Stack |
| --- | --- | --- |
| `packages/ops` | Ops, the daemon. One connection per Herdr session and per Rex server (this machine's or, over the tailnet, another's), merged into one fleet of sessions, workspaces and panes, serves the plugin | Rust (cargo workspace) |
| `packages/plugin` | LCARS, the Stream Deck plugin. Paints keys, dials and the touch strip; forwards presses to Ops | TypeScript, `@elgato/streamdeck` |

Recon notes, with recorded frames as test fixtures: [docs/herdr-api.md](docs/herdr-api.md) for the Herdr socket, [docs/rex-api.md](docs/rex-api.md) for Rex.

Names follow Herdr. A **machine** is a computer Ops reaches directly or over SSH. A **session** is one Herdr server on a machine (`herdr` starts `default`, `herdr --session NAME` a named one; `herdr session list` shows them). A session holds **workspaces**, a workspace holds **panes**, and a pane may run an **agent**. Ops connects to each session listed in `ops.toml`; the deck shows them as Session Keys, Workspace Keys and agent (Inbox) keys. Design: [docs/adr/0003-herdr-naming-and-session-filters.md](docs/adr/0003-herdr-naming-and-session-filters.md).

Agents running in Rex count too. One `source = "rex"` entry is a Rex server (this machine's, or another's with `server`) as one session: each Rex session is a workspace, each terminal a pane, and the agent's state is what it reports with OSC 7501 program status. See [Agents in Rex](#agents-in-rex) and [docs/adr/0004-rex-as-an-agent-source.md](docs/adr/0004-rex-as-an-agent-source.md).

## Screenshots

Stream Deck XL, agent wall page, top-down: Session Keys and Workspace Keys on row 1 (machine tag, page counter, agent count), a 14-key agent wall on rows 2–3 (session tag top-right, agent logo, state colour, pane title), the global keys, a fifth Session Key and the third-party usage keys on row 4.

![Stream Deck app showing the XL LCARS page](docs/images/stream-deck-xl-wall.png)

Stream Deck +: eight paged Inbox Keys, the fleet bar on the touch strip (one block per session, page and effort read-outs) and the four dials.

![Stream Deck app showing the Plus LCARS page](docs/images/stream-deck-plus.png)

15-key MK.2, travel page: six Inbox Keys, four Session Keys, Attach keys for the remote machine over mosh and tmux, Dictate, Stop All and Mute Bell.

![Stream Deck app showing the MK.2 LCARS travel page](docs/images/stream-deck-mk2-travel.png)

## Status

| Milestone | State |
| --- | --- |
| 1. Recon of the Herdr socket API | done |
| 2. Ops v0: per-session event subscriptions, merged `FleetView`, loopback HTTP + WebSocket | done |
| 3. Plugin v0: Inbox Key on the Stream Deck +, tap focuses the pane | done |
| 4. Plus dials and touch strip | done |
| 5. Conn (long-press confirm), done ping | done; Claude Code hooks deferred (Herdr events are the signal) |
| 6. Remote and global keys | done on the XL; travel profile waits for the small deck |
| 7. XL status wall | done |
| 8. Packaging, launchd, install | done (agent load and skill link are explicit steps) |

## Requirements

- macOS, Stream Deck app 7.1+ (developed on 7.6), a Stream Deck +, XL or 15-key MK.2
- [Herdr](https://herdr.dev) 0.9.x on every machine (protocol 22), or [Rex](https://www.superlogical.com/rex) on this Mac, or both
- Building from source: Rust stable (`cargo`), Node 20.5+, `npm i -g @elgato/cli` for packing or linking the plugin
- Remote machines: SSH alias in `~/.ssh/config`, reachable over Tailscale

## Install

### From a release

Each [GitHub Release](https://github.com/gAmUssA/lcars/releases) carries `ops-vX.Y.Z-macos-arm64`, `io.gamov.lcars.streamDeckPlugin`, `install.sh`, the launchd plist template and `SHA256SUMS`. Ops, the plugin and the manifest share the release number.

```sh
shasum -a 256 -c SHA256SUMS                       # after downloading the assets into one folder
chmod +x ops-vX.Y.Z-macos-arm64 install.sh
open io.gamov.lcars.streamDeckPlugin              # the Stream Deck app installs it
./install.sh --binary ./ops-vX.Y.Z-macos-arm64    # ~/.local/bin/ops (quarantine stripped), ops.toml, plist (not loaded)
$EDITOR ~/.config/ops/ops.toml
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.gamov.lcars.ops.plist
```

### From source

From a fresh clone on the Mac the decks are plugged into:

```sh
make build            # cargo build --release + npm ci + plugin bundle
make install          # ~/.local/bin/ops, ~/.config/ops/ops.toml (if absent), launchd plist (not loaded)
$EDITOR ~/.config/ops/ops.toml   # one [[sessions]] block per Herdr session, one source = "rex" block for Rex
ssh -fNM -o ControlPath=~/.ssh/cm-<alias> -o ControlPersist=8h <alias>   # once per remote machine, after login
make start            # loads io.gamov.lcars.ops: runs now and at every login
make pack             # packages/plugin/dist/io.gamov.lcars.streamDeckPlugin, double-click to install
```

`make status`, `make stop`, `make restart`, `make uninstall` manage the agent; Ops logs to `~/Library/Logs/lcars/ops.log`. `make install-skill` links the `lcars` Claude Code skill into `~/.claude/skills` so an agent can re-author deck pages later; see [docs/skill-install.md](docs/skill-install.md).

Every push to `main` also uploads `ops-macos-arm64` and `io.gamov.lcars.streamDeckPlugin` as workflow artifacts (Actions › CI).

Then lay out the decks in the Stream Deck app from the **LCARS** category, or let the skill write pages for you. macOS asks once for Automation consent the first time a key drives iTerm2.

## Supported agents

Ops shows whatever Herdr detects; the plugin draws a logo for the agents below and a two-letter code for anything else.

| Agent | Logo | Code | Agent | Logo | Code |
| --- | --- | --- | --- | --- | --- |
| Claude Code | yes | CL | Kimi | yes | KM |
| Codex | yes | CX | OpenCode | yes | OC |
| GitHub Copilot | yes | CP | Kilo | yes | KL |
| Cursor | yes | CU | Hermes | yes | HM |
| Devin | yes | DV | Qoder CLI | yes | QC |
| Droid | no | DR | Pi | yes | PI |
| Grok | yes | GK | OMP | yes | OM |
| Qwen Code | yes | QW | Letta | no | LT |
| Mastra Code | yes | MC | Antigravity CLI | yes | AG |

Claude Code-only controls (the Effort dial) act on Claude panes alone.

## Security model

- Ops listens on loopback only; `allow_remote_listen = true` is required to bind anything else, and the config refuses otherwise.
- Every endpoint except `/healthz` needs `Authorization: Bearer <token>`. Ops writes the token to `~/.local/state/ops/token` (mode 0600, `OPS_STATE_DIR` overrides) and the plugin reads it as the same user. Loopback is shared by every account on a Mac; the token is what keeps another local user from pressing keys in your agents.
- `send_keys` relays confirming keys (Enter and the like) only to a `blocked` pane; Escape and Ctrl-C pass in any state. Conn in the plugin adds the long-press requirement on top.
- Actions on a disconnected session are refused with 503, and the keys dim so a stale colour is not mistaken for a reading.

## Build

```sh
cd packages/ops && cargo build && cargo test
cd packages/plugin && npm ci && npm run typecheck && npm test
```

## Run Ops

```sh
cd packages/ops
mkdir -p ~/.config/ops && cargo run -q -- --print-default-config > ~/.config/ops/ops.toml
# edit the [[sessions]], then:
cargo run -q
curl -s -H "Authorization: Bearer $(cat ~/.local/state/ops/token)" http://127.0.0.1:7677/fleet | jq .
```

Sessions on another machine ride an SSH ControlMaster you open once after login (1Password holds the keys, Ops never prompts); every session on that machine shares it:

```sh
ssh -fNM -o ControlPath=~/.ssh/cm-mini -o ControlPersist=8h mini
```

Ops logs to stdout; `RUST_LOG=ops=debug` for the subscription detail. Design record: [docs/adr/0001-ops-architecture.md](docs/adr/0001-ops-architecture.md).

## Run the plugin (development)

```sh
cd packages/plugin
npm ci && npm run build
streamdeck dev            # once: enables developer mode in the Stream Deck app
npm run link              # symlinks io.gamov.lcars.sdPlugin into the app
npm run restart           # after each build
```

Plugin logs land in `packages/plugin/io.gamov.lcars.sdPlugin/logs/`. The property inspector's **Ops address** is global and defaults to `http://127.0.0.1:7677`.

### Agents in Rex

Add this machine's Rex server to `ops.toml`:

```toml
[[sessions]]
name = "rex"
source = "rex"
```

- Every Rex session shows as a workspace and every terminal in it as a pane. Rex sessions opened later appear on their own.
- An agent's state is what it reports with OSC 7501 program status: Claude Code and Codex do once Rex's hooks are installed (`rex skill setup`). A terminal that reports nothing is a shell and gets no key.
- Rex keeps an agent's `done` until it reports again, so Ops decides when you have seen it: a done turns idle when you tap the key, when you switch to that pane in Rex, or 12 hours after the agent finished.
- A blocked agent's key shows the question it sent, or the one Ops reads from its screen. Conn and Escape work through `rex send-key`; prompts through `rex send`.
- A tap selects the Rex session and tab in the Rex app, focuses the pane and brings Rex to the front. Scrolling a Rex pane from the Pane Dial is not supported.
- Ops uses the `rex` command from PATH or inside `/Applications/Rex.app`; set `rex = "/path/to/rex"` to override. It never starts a Rex server: while Rex is closed the session shows offline. The Session Key tags it `REX`.

Rex on another Mac (for a deck away from the machine running the agents) works through Rex's own tailnet serving, not SSH ([ADR 0005](docs/adr/0005-remote-rex-over-the-tailnet.md)). On that machine, `rex server tailscale on` turns serving on and `rex server status` prints the `https://` endpoint. Then add:

```toml
[[sessions]]
name = "studio"
source = "rex"
server = "https://studio-rex.example.ts.net"   # or a `rex hosts` label
```

- Every Rex call gets `-S <server>`. Rex admits the caller by Tailscale identity (the node owner by default), and `rex -S <server> whoami` checks it.
- This Mac needs Rex installed for the `rex` command. Its own Rex server does not have to run.
- The Session Key names the machine instead of `REX`: the endpoint's first label without the `-rex` Rex gives its tailnet node (`studio-rex.…` → `STUDIO`), or the `rex hosts` label as given.
- A tap selects the pane on the remote server and brings this Mac's Rex.app forward. When the remote server has no app client, or more than one, only the pane focus happens.

### Desktop banners

Set `[banners] enabled = true` in `ops.toml` (needs `brew install vjeantet/tap/alerter`) and Ops raises a macOS banner whenever an agent in any configured session blocks or finishes a turn you were not watching (Herdr `done`; a turn that ends in the focused pane stays quiet). The banner names the agent, project and session, and shows the blocked question when Ops read one. A click focuses the pane and reveals the iTerm session showing it, or brings Rex to the front for a Rex pane. While banners are on, the [herdr-notify](https://github.com/gAmUssA/herdr-notify) plugin sees `X-Ops-Banners: on` on `/healthz` and stays silent. Each event sounds once: the banner plays it and the deck's bell skips it, or with `sound = false` the banner is silent and the bell plays. Mute Bell mutes only the bell. Only sessions listed in `ops.toml` are watched: give each named Herdr session its own `[[sessions]]` entry. Design: [docs/adr/0002-desktop-banners.md](docs/adr/0002-desktop-banners.md).

### Inbox Key

One Herdr agent pane per key, slot 1 = most urgent (blocked first, then most recently changed). Colour is the agent state (orange working, red blocked, green done, grey idle; `done` is a turn that finished while nobody was looking at the pane, cleared when it is focused), the badge is the agent kind, the corner tag is the session when more than one is configured, the text is the pane title, or the question the agent is asking while it is blocked. Short tap focuses the pane through Ops, which reveals the iTerm2 session showing it; iTerm2 is raised with AppleScript only when Ops could not (remote sessions). Long press is Conn, below.

### Conn and the done ping

- When an agent blocks, Ops reads its screen once and the key (and the ticker) show the question it is asking instead of the pane title.
- **Conn** is a long press (400 ms or more) on an Inbox Key whose agent is `blocked`: Ops presses Enter in that pane, which confirms whatever the agent's dialog has highlighted. A short tap never does this; a long press on a non-blocked key only blinks.
- **Done ping**: when an agent enters `blocked` or finishes a turn (`working` → `idle`), its key blinks and a system sound plays (Ping for blocked, Glass for done). The first view after a reconnect only primes the baseline. Mute with the **Bell** setting on any Inbox Key.

### Session Key

One Herdr session per key, in the order Ops lists them (by name). Colour is the worst agent state in the session, the subtitle counts its agents (or the blocked ones, or `offline`), the top-left corner names the machine (`LOCAL` on this one, `REX` for this machine's Rex server, the machine's name for another machine's). Tap filters the agent keys and the Workspace Keys to that session, with an orange ring on the key; tap it again to show every session. Long press turns the agent wall to its next page on this deck; the top-right corner shows the page (`1/2`) whenever the wall has more agents than keys.

A filter never hides a question: a blocked agent in another session stays on the wall, first, with its session tag. The Plus fleet bar and the Session Dial set the same filter.

### Workspace Key

One Herdr workspace per key, ordered by session then Herdr's workspace number; under a session filter only that session's workspaces show. Colour is Herdr's roll-up of the agents inside, the subtitle counts agents, a white ring marks the workspace that session's Herdr is showing. Press switches Herdr to the workspace (`workspace.focus` via Ops), raises iTerm2 and narrows the agent keys to it (orange ring); press it again to widen them.

### Global keys

| Key | Press |
| --- | --- |
| Attach | opens an iTerm2 window running `herdr` locally, `ssh -t <alias> herdr`, `mosh <alias> -- herdr` or `ssh -t <alias> tmux attach` (machine and mode per key) |
| Stop All | first press arms (SURE? with the busy count, 4 s); second press sends Escape to every working or blocked agent through Ops |
| Dictate | raises iTerm2 and clicks Edit › Start Dictation |
| Mute Bell | toggles the done-ping sound |

macOS asks once for Automation consent ("Stream Deck wants access to control iTerm" and "System Events") the first time Attach, Dictate or a focusing tap runs. Until you click Allow those keys show an alert.

### Dials and touch strip (Stream Deck +)

| Dial | Rotate | Press | Strip segment |
| --- | --- | --- | --- |
| 1 Scroll | page the Inbox Keys (8 per page) | back to page 1 | fleet bar |
| 2 Session | cycle the session filter: all → each session | show all sessions | fleet bar |
| 3 Effort | pick a Claude Code effort level (low … max) | send `/effort <level>` to the focused Claude pane | fleet bar |
| 4 Pane | scroll the focused pane's terminal (3 rows per tick); in ticker mode, cycle blocked agents | toggle fleet bar / inbox ticker | fleet bar |

The strip is one 800×100 scene sliced per dial. Fleet bar: one block per session coloured by its worst agent state with counts, tap a block to filter the keys to that session (tap again to clear); spare blocks show page, effort and the filter. Inbox ticker: the oldest blocked agent with its session and title, tap to focus it. The strip dims when Ops is unreachable.

### XL agent wall

The XL page "LCARS" reads top-down, session → workspace → agent: row 1 is four Session Keys and four Workspace Keys, rows 2–3 are 14 Inbox Keys in **wall** layout (slot n is the n-th agent under the filter in Ops's order, blocked first, then most recent; a long press on a Session Key turns the page), row 4 the global keys and a fifth Session Key for a fifth session. New agents appear as soon as Ops sees their first status event; keys beyond the agent count stay black. The last two keys of rows 3 and 4 hold the third-party usage keys: Claude & Codex Usage (`com.singerous.ai-limits`) and AI Usage (`com.len.limits`), one Claude and one Codex key each. Those plugins ship encrypted manifests, so their keys are written as raw actions with the ids read from their bundled code.

### Travel deck (15-key MK.2)

Page "LCARS travel": six Inbox Keys in wall layout, four Session Keys, Attach keys for the remote machine over mosh and tmux, Dictate, Stop All and Mute Bell.

### Deck layout

The LCARS keys on every deck live in `~/.config/ops/decks.json`:

```bash
make deck-export   # write the file from the pages as they are now (once)
make deck-diff     # list what the file would change
make deck          # back up the pages, quit Stream Deck, write them, relaunch
```

A page lists its keys by column and row:

```json
{ "name": "LCARS", "model": "20GBD9901", "profile": "…", "page": "…",
  "keys": { "0,0": { "action": "inbox", "settings": { "slotIndex": "0", "display": "title" } } },
  "dials": { "0,0": { "action": "dial.scroll" } } }
```

Only pages whose name starts with `LCARS` are touched. An LCARS key missing from the file is removed, and keys of other plugins stay where they are. `make deck` leaves Stream Deck running when nothing differs; otherwise the decks go dark for about ten seconds and the old pages are kept in `~/.local/state/ops/deck-backups`. For a new deck, add an empty page named LCARS in the Stream Deck app, then run `node scripts/deck-layout.mjs export --force`. Design: [docs/adr/0006-deck-layout-file.md](docs/adr/0006-deck-layout-file.md).

## License

[MIT](LICENSE). Third-party notices for the plugin are in [packages/plugin/THIRD_PARTY_NOTICES.md](packages/plugin/THIRD_PARTY_NOTICES.md).
