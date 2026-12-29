# 0006 — Deck layouts from a file

- Status: accepted
- Date: 2026-12-29

## Context

The keys on the LCARS pages were placed by hand: a one-off script over Elgato's `ProfilesV3` files, or streamdeck-mcp's `ProfileManager`. Every change of machines or sessions repeated that work, and nothing recorded what a page should look like.

The Stream Deck app has no command line for pages. It keeps each page in a `manifest.json`, holds them in memory while it runs, and writes them back when it quits. An edit made while it runs is lost.

Options considered:

1. **JSON beside `ops.toml`, applied by a Node script (chosen).** The pages are JSON already and the plugin needs Node anyway, so this adds no dependency.
2. **TOML beside `ops.toml`.** It matches the Ops config, but Node has no TOML parser, and Ops would have to learn Elgato's file format to do it in Rust.
3. **A layout in the repo with per-machine overrides.** Page ids, profile ids and Attach targets differ per machine, so nearly every line would be an override. Attach targets are machine names, which stay out of the repo.
4. **Ops sizes the deck from its sessions.** A plugin cannot place or remove keys through the Stream Deck SDK, so Ops would still need this file edit and an app restart for each change.

## Decision

- `~/.config/ops/decks.json` describes the LCARS pages on one machine: `version` 1 and, per page, its name, deck model, profile id, page id, `keys` and `dials`. A cell is `"col,row": { "action": "inbox", "settings": { … } }`; the action is the plugin action id without `io.gamov.lcars.`.
- `scripts/deck-layout.mjs` owns the format. `make deck-export` writes the file from the current pages, `make deck-diff` lists what would change, and `make deck` applies it.
- Only pages named `LCARS…` are read or written. On those pages, only LCARS keys belong to the file: an LCARS key missing from it is removed, and other plugins' keys are left alone. Placing an LCARS key over one of them is an error.
- `make deck` does nothing when the pages match. Otherwise it quits Stream Deck, plans again from what the app just saved, copies each changed page to `~/.local/state/ops/deck-backups/<time>/`, writes, checks the result and relaunches the app.
- The file is the operator's to edit. A later format gets a new `version`; the script refuses versions it does not know.

## Consequences

- Easier: moving a key is an edit and `make deck`, and `make deck-diff` shows drift.
- Harder:
  - The decks go dark for about ten seconds on each apply that changes something. After a relaunch the app sometimes fails to start a deck; replugging it brings it back.
  - Elgato's page format is undocumented and can change with an app update. Backups are the way back: quit Stream Deck, copy the page over, relaunch.
  - The script does not create pages. Add an empty page named LCARS in the Stream Deck app, then run `make deck-export`.
  - A deck model the script does not know needs its grid added to `MODELS`.
