---
# lcars-v5yb
title: Rex as an agent source
status: in-progress
type: feature
created_at: 2026-11-28T20:25:32Z
updated_at: 2026-11-28T20:25:32Z
---

Agents now also run in Rex (superlogical's terminal multiplexer). Rex reports each program's state through OSC 7501 program status records (idle, working, done, blocked with kind, error), streams them as `program_status_changed` events, and exposes a CLI (`rex events --all --json`, `rex do`, `rex send`, `rex focus`). Ops should show those agents on the deck like Herdr ones.

Mapping: one Rex server = one Ops session (`source = "rex"`); a Rex session = a workspace; a Rex window = a tab; a Rex terminal block = a pane.

## Checklist

- [x] Record Rex fixtures (events stream, session snapshot) into docs/fixtures
- [x] Ops: `[[sessions]] source = "rex"` config, Rex CLI runner that never autostarts a server
- [x] Ops: Rex state machine (snapshot + events -> panes, workspaces) with fixture tests
- [x] Ops: Rex client loop (events stream, resnapshot on layout change, reconnect)
- [x] Ops: actions for Rex panes (focus + raise Rex, send keys, prompt, workspace focus; scroll refused)
- [ ] Plugin: session `source` shown on the Session Key
- [ ] Docs: ADR 0004, AGENTS.md (agent sources, terminal), README, docs/rex-api.md, skill, CHANGELOG
- [ ] Install on the Studio, verify Rex agents on the deck
