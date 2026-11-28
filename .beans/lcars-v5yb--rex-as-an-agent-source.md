---
# lcars-v5yb
title: Rex as an agent source
status: completed
type: feature
priority: normal
created_at: 2026-11-28T20:25:32Z
updated_at: 2026-11-28T20:38:52Z
---

Agents now also run in Rex (superlogical's terminal multiplexer). Rex reports each program's state through OSC 7501 program status records (idle, working, done, blocked with kind, error), streams them as `program_status_changed` events, and exposes a CLI (`rex events --all --json`, `rex do`, `rex send`, `rex focus`). Ops should show those agents on the deck like Herdr ones.

Mapping: one Rex server = one Ops session (`source = "rex"`); a Rex session = a workspace; a Rex window = a tab; a Rex terminal block = a pane.

## Checklist

- [x] Record Rex fixtures (events stream, session snapshot) into docs/fixtures
- [x] Ops: `[[sessions]] source = "rex"` config, Rex CLI runner that never autostarts a server
- [x] Ops: Rex state machine (snapshot + events -> panes, workspaces) with fixture tests
- [x] Ops: Rex client loop (events stream, resnapshot on layout change, reconnect)
- [x] Ops: actions for Rex panes (focus + raise Rex, send keys, prompt, workspace focus; scroll refused)
- [x] Plugin: session `source` shown on the Session Key
- [x] Docs: ADR 0004, AGENTS.md (agent sources, terminal), README, docs/rex-api.md, skill, CHANGELOG
- [x] Install on the Studio, verify Rex agents on the deck

## Summary of Changes

- Ops reads this machine's Rex server as one session (`source = "rex"`): Rex sessions are workspaces, terminals are panes, state comes from OSC 7501 program status via `rex events --all --json` plus one Lua snapshot per Rex session. Never starts a Rex server.
- Actions on Rex panes: focus (select session/window, focus block, raise Rex.app, reported as revealed), Conn and keys via `rex send-key`, prompts via `rex send` on stdin; scroll refused.
- Sessions carry `source`; the Session Key tags Rex `REX`.
- Fixtures recorded from throwaway Rex sessions; 17 Rex tests plus model/relay/config tests; live check on the Studio: 5 Rex sessions, 6 agents, a probe followed through working/blocked/done, focus and Conn through the Ops API.
- ADR 0004, docs/rex-api.md, AGENTS.md (agent sources, terminals, Rex rules), README "Agents in Rex", skill, CHANGELOG.
- Not covered: a remote Rex server (`rex -S`), scrolling Rex panes, knowing which Rex session the app shows.
