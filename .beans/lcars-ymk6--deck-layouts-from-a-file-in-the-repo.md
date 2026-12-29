---
# lcars-ymk6
title: Deck layouts from a file in the repo
status: completed
type: feature
priority: normal
created_at: 2026-12-07T19:21:23Z
updated_at: 2026-12-29T06:16:18Z
---

Stream Deck pages are re-authored by hand (streamdeck-mcp ProfileManager or direct manifest edits), so every change of machines or sessions needs a session to move keys. Describe each LCARS page (device model, profile and page ids, key grid of action + settings) in a file in the repo and apply it with one command (make deck): back up the page, quit Stream Deck, write the manifests, relaunch, verify.

Open questions:
- Format: TOML beside ops.toml, or JSON in the repo with per-machine overrides
- Only pages LCARS created; never the operator's own pages
- Generate the file from the current pages first, so the first apply is a no-op
- Could Ops size the deck from its sessions (number of Session Keys, wall slots) so a new machine needs no layout change at all

- [x] Design and format
- [x] Export current pages to the file
- [x] make deck applies it (backup, quit, write, relaunch)
- [x] Tests on fixture manifests

## Summary of Changes

JSON at ~/.config/ops/decks.json, written by make deck-export, compared by make deck-diff and applied by make deck (ADR 0006). Only LCARS keys on pages named LCARS belong to the file. Exporting the three real pages and diffing them showed no change. make deck has not yet been run with a real change on the decks. Ops does not size the deck: the Stream Deck SDK cannot place keys.
