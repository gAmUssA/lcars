# Rex as an agent source: what it actually does

Observed against Rex server 0.0.1793981048 (CLI 0.1.0-preview.25, app 0.1.0-preview.37) on Studio, 2026-11-28. Reference: [Program Status Protocol](https://www.superlogical.com/rex/docs/build/program-status.md), [Events](https://www.superlogical.com/rex/docs/reference/events.md), `rex api describe`, `rex <command> --help`. Recorded frames are in `docs/fixtures/rex-*`.

## Shape

- One Rex server per machine, reached through a Unix socket (`~/Library/Application Support/rex/server.sock`) by the `rex` CLI. The CLI ships inside the app at `/Applications/Rex.app/Contents/Helpers/Rex Server.rex/Contents/MacOS/rex` and is not on PATH by default.
- A server holds **sessions** (Rex's word; LCARS calls them workspaces), a session holds **windows** (tabs), a window holds **blocks** (panes). Terminal blocks have creator `com.superlogical.terminal`. Window and block labels are generated (`Window 78e1fac5`, `shell`) unless someone renames them; the terminal title is the useful label.
- Every CLI call starts a missing server by default. Ops always passes `--autostart=false`.

## Program status (OSC 7501)

- A program reports `ESC ] 7501 ; key=value:key=value ESC \`. Keys: `state` (`idle`, `working`, `done`, `blocked`, `error`, or `clear`), `kind` (`permission`, `question`, `auth`, with `blocked`), `app` (`claude-code`, `codex`, …), `msg` and `title` (base64), `id` (child records; absent for the root record).
- Each report replaces its record. The terminal keeps a record per id; `rex.block.call('com.superlogical.terminal', 'program_status', {block_id = …})` returns them as `{"records": [...]}`, and an empty set as `{}`.
- `done` means finished and not yet seen, but Rex keeps the record until the agent reports again (usually its next prompt): the spec lets a terminal stop *showing* it, not remove it. On 2026-11-28 one block still reported a done from ten days earlier. `working` and `blocked` drop when the process exits or a new shell prompt starts. Claude Code (with Rex's hook from `rex skill setup`) reports `app=claude-code` with a one-line `msg`; Codex reports `app=codex`.
- Ops uses the root record only: agent from `effective_app` (`claude-code` becomes `claude`), state as-is except `error`, which shows as `done`.
- Ops keeps its own seen marker per block, keyed by the done report's `updated_at`. A done shows as idle once the deck focuses the pane, once focus moves onto the block inside Rex (a change of the active window or its focused block after the report), or 12 hours after the report. A later done report shows again. Rex's own record is untouched. A blocked record's `msg` is the question; when there is none, Ops reads the screen once with `rex capture` and takes the question the way it does for Herdr.

## Events

- `rex events --all --json` streams every session's events, one JSON object per line. Terminal events come wrapped twice: `session_event` → `block_event` with `name` (`program_status_changed`, `program_status_removed`, `title_changed`, `pwd_changed`, …).
- `program_status_changed` fires on every report, even one that only moves `updated_at`. Its payload is `{id, record, reason}`; `id` is `""` for the root record.
- Structure changes arrive as `window_created`, `window_closed`, `block_created`, `block_closed`, `active_window_changed`, `session_label_changed`, each followed by `session_view_changed` with a revision. Server-level `session_created` and `session_destroyed` carry no `session_event` wrapper.
- Client connects, disconnects and owner changes are frequent (every CLI call is a client) and carry nothing Ops needs.
- Without `--all`, `rex events` reports only session creation and removal; `-s SESSION` follows one session.

## Reads

- `rex ls --json` lists sessions in Rex's order.
- `rex do -s SESSION -e <lua>` runs a script against one session. Ops's snapshot script (`packages/ops/crates/ops/src/rex/snapshot.lua`) returns `rex.session.view{}` plus each terminal block's `program_status`, `title` and `process` in one call (about 35 ms). `pwd` is empty unless the shell reports it, so the working directory comes from `process.foreground.cwd`.
- `rex api call server.version` returns `{rex_version, api_revision, …}` and fails when no server runs.

## Actions

- Text: `rex send -s SESSION -b BLOCK` reads the text from stdin (kept out of argv), then `rex send-key … enter`.
- Keys: `rex send-key -s SESSION -b BLOCK escape ctrl+c enter` (Rex's key syntax; `esc` from Herdr becomes `escape`).
- Showing a pane: `rex do -C CLIENT session.select session_id=… window_id=…` runs on this machine's Rex.app, then `rex focus -s SESSION BLOCK`, then `open -b com.superlogical.rex` raises the app. Without `-C`, Rex picks the app client only when exactly one is connected and otherwise fails with `client target default is ambiguous: multiple app clients are connected` (Rex 1.0.2-preview.1). Ops finds this machine's Rex.app in `rex client ls --json`: the one connected `info.kind = "app"` client whose `principal.transport` is `unix`; a Rex.app on another Mac attaches over `tailscale`. With no single such client, Ops skips the select and still focuses the block.
- No scroll API for a terminal block was found; Ops refuses scroll on Rex panes.
- The app client does not report which session it shows, so Ops cannot tell which Rex session is in front; `focused` means the focused block of the session's active window.

## Remote servers

Observed 2026-12-04 on Studio, calling its own server through its tailnet endpoint (the same calls a second Mac makes).

- A Rex server can serve its API on the tailnet: `rex server tailscale on`, or `rex server run --tailscale`. `rex server status` then prints `tailscale: running · <node>.<tailnet>.ts.net` and an `https://` endpoint. Callers are admitted by Tailscale identity, the node owner by default (`--tailscale-allow-tailnet-members` widens that). `--allow-anonymous` is only for plain TCP listeners; Ops never uses it.
- Every command takes `-S SERVER`: an address (a value with a port is always an address; the `https://` endpoint works) or a label from `rex hosts`. Labels live in the Rex "home" and every device that follows that home sees them. With no reachable home, use the address.
- `rex -S <endpoint> whoami` reports `you: <account> over tailscale via tailscale from <node>, acting as <user>`.
- These work unchanged over `-S`:
  - reads: `ls --json`, `api call server.version`, `do -s S -e <lua>` (the snapshot), `capture`;
  - `events --all --json`, which streams the same `session_event` → `block_event` lines;
  - actions: `send` (stdin), `send-key`, `focus -s S B` and `do session.select`.
- `client ls --json` lists the server's clients. The app client has `info.kind = "app"`. A Rex.app on another Mac attached to the same server adds a second app client (seen 2026-12-07: Mini's Rex.app on Studio's server); then `rex do session.select` needs `-C`. Against a remote server Ops does not know which app client is this machine's, so it runs the select without `-C`, logs a failure and still focuses the block (ADR 0005).
- `--autostart=false` still applies: with `-S` it never starts a server on either machine.

