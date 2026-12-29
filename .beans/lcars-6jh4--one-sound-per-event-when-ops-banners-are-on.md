---
# lcars-6jh4
title: One sound per event when Ops banners are on
status: completed
type: task
priority: normal
created_at: 2026-10-20T21:08:58Z
updated_at: 2026-12-29T06:08:07Z
parent: lcars-e15d
---

With banners on, the deck bell and the banner both sound. Pick one owner: a [banners] sound switch, and the plugin skips afplay when the view says Ops banners carry the sound.

## Summary of Changes

The fleet view carries banner_sound (banners on and sound = true). The plugin bell skips blocked and done flips then, and still rings for a turn that ends idle, which raises no banner. ADR 0002, README and ops.toml.example say who rings.
