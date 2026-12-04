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

- Pages are written with streamdeck-mcp's `ProfileManager` (`write_page`), which quits and relaunches the Stream Deck app. Warn the user that the decks go dark for about ten seconds.
- Never overwrite the user's own pages: create a new page (`create_new=True`) or write only to a page LCARS created.
- Button fields: `key` or `position "col,row"`, `controller` (`keypad` or `encoder`), `plugin_uuid "io.gamov.lcars"`, `action_uuid` one of `io.gamov.lcars.inbox`, `.workspace`, `.session`, `.dial.scroll`, `.dial.machine`, `.dial.effort`, `.dial.pane`, `.attach`, `.stop-all`, `.dictate`, `.mute-bell`, and `settings` (Inbox Key: `slotIndex`, `display`, `layout` paged or wall; Workspace Key and Session Key: `slotIndex`; Attach: `target`, `mode`). `.dial.machine` is the Session Dial; its id predates the rename.
- Original Stream Deck XL models report `20GAT9901` and the 15-key MK.2 `20GAA9902`, which the tool's layout table lacks: set `MODEL_LAYOUTS["20GAT9901"] = {KEYPAD: (8, 4)}` and `MODEL_LAYOUTS["20GAA9902"] = {KEYPAD: (5, 3)}` before writing.
- Marketplace plugins (usage rings) ship encrypted manifests: write their keys as raw `action` dicts with the UUIDs read from the plugin's bundled `bin/plugin.js`.
- Verify with a screenshot of the Stream Deck app window (`screencapture -x`, crop to the window bounds from System Events). Finish here.
