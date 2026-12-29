---
name: lcars
description: Operate and re-author the LCARS Stream Deck console for Herdr coding agents. Use when the user mentions LCARS, Ops, the Stream Deck agent wall, inbox keys, Conn, deck pages or profiles, or wants keys and dials laid out on a Stream Deck.
---

# LCARS Skill

Process steps in order. Do not skip ahead.

## Step 1 — Locate the install

- Repo: the directory holding this skill's `packages/` (default `~/projects/lcars`). Read `CLAUDE.md` and `docs/HANDOFF.md` there before changing anything.
- Ops: binary `~/.local/bin/ops`, config `~/.config/ops/ops.toml`, launchd label `io.gamov.lcars.ops`, log `~/Library/Logs/lcars/ops.log`. `curl -s -H "Authorization: Bearer $(cat ~/.local/state/ops/token)" http://127.0.0.1:7677/fleet` shows the merged view (`api` 2: Herdr `sessions`, their `panes` and `workspaces`); every endpoint but `/healthz` needs that token.
- Plugin: `packages/plugin/io.gamov.lcars.sdPlugin` linked into the Stream Deck app; log in its `logs/` folder. Rebuild with `npm run build` and `npm run restart` in `packages/plugin`.
- Proceed immediately to Step 2.

## Step 2 — Pick the change

- Key behaviour, colours, labels: edit `packages/plugin/src/core/render.ts` or the action in `packages/plugin/src/actions/`, run `npm test`, rebuild, restart.
- Session list or transport: edit the `[[sessions]]` in `~/.config/ops/ops.toml` (one per Herdr session; `herdr session list` on a machine prints each socket; one `source = "rex"` entry per Rex server, this machine's or another's with `server = "<tailnet https endpoint>"`, see `docs/rex-api.md` and ADR 0005), then `make restart` (launchd) or restart the `ops` process. Sessions on another machine set `machine` to its SSH alias and need an SSH ControlMaster the user opens: `ssh -fNM -o ControlPath=~/.ssh/cm-<alias> -o ControlPersist=8h <alias>`.
- Deck layout (which key is where): proceed to Step 3. Finish here otherwise.

## Step 3 — Re-author a deck page

- The LCARS keys are in `~/.config/ops/decks.json` (README, Deck layout; ADR 0006). Without that file, run `make deck-export` first.
- Run `make deck-diff` before editing. If it lists changes, the pages were edited in the app: ask the user which side wins before going on.
- Edit the cells: `"col,row": { "action": …, "settings": … }`. Actions: `inbox`, `workspace`, `session`, `attach`, `stop-all`, `dictate`, `mute-bell` under `keys`; `dial.scroll`, `dial.machine`, `dial.effort`, `dial.pane` under `dials`. `dial.machine` is the Session Dial; its id predates the rename.
- Settings: Inbox Key `slotIndex`, `display`, `layout` (`paged` or `wall`); Workspace Key and Session Key `slotIndex`; Attach `target`, `mode`. Slot numbers are strings and start at `"0"`.
- Run `make deck-diff` again and check that it lists only the intended changes.
- Warn the user that the decks go dark for about ten seconds, then run `make deck`.
- Only pages named LCARS are written. Never rename one of the user's own pages to get around that; ask them to add an empty page named LCARS.
- Keys of other plugins (usage rings) are not in the file. Place those in the Stream Deck app.
- Verify that `make deck-diff` says the decks match, and that each deck started: `grep -E "Device connected|FAILED" ~/Library/Logs/ElgatoStreamDeck/StreamDeck.log`. A deck that failed keeps its last picture but ignores presses until it is replugged. Finish here.
