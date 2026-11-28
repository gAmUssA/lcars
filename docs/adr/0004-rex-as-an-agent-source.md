# 0004 — Rex as a second agent source

- Status: accepted
- Date: 2026-11-28

## Context

AGENTS.md said Herdr is the only agent source and iTerm2 the only terminal. The operator now also runs coding agents in Rex, superlogical's terminal multiplexer, and asked for those agents on the deck. Rex is not a Herdr client: it has its own server, sessions, windows and blocks. Programs inside it report their state with the OSC 7501 Program Status Protocol (`idle`, `working`, `done`, `blocked` with a kind, `error`), and the `rex` CLI exposes snapshots (`rex do` with Lua), an event stream (`rex events --all --json`) and input (`rex send`, `rex send-key`, `rex focus`). `docs/rex-api.md` records what was observed.

Options considered:

1. Run Herdr inside Rex so Herdr stays the only source. Rejected: the operator runs agents in Rex tabs directly; the deck would miss them.
2. Speak Rex's socket protocol from Rust. Rejected for now: it is undocumented; the CLI and its JSON output are documented, versioned and what Rex's own agent tooling uses.
3. Treat Rex as a second source behind the existing Ops model, through the CLI (chosen).

Mapping options for the hierarchy: one Ops session per Rex session (many config entries, sessions come and go), or one Ops session per Rex server with Rex sessions as workspaces (chosen: one config entry, new Rex sessions appear on their own, and Rex sessions are project-sized like Herdr workspaces).

## Decision

- `[[sessions]] source = "rex"` makes this machine's Rex server one Ops session. Rex sessions are workspaces, Rex windows are tabs, terminal blocks are panes. The block's root program status record gives the agent (`effective_app`, `claude-code` read as `claude`) and the state; `error` shows as `done`. A block without a record is a shell.
- Ops drives the `rex` CLI with `--autostart=false`: it never starts a Rex server. It snapshots each Rex session once with a Lua script, follows one `rex events --all --json` stream, re-reads a session after layout events, and hands the model the session's whole pane and workspace lists (`SessionEvent::Replace`). No polling.
- Actions: focus selects the Rex session and window in the Rex app, focuses the block and raises Rex.app, and reports the pane as revealed; prompts and keys go through `rex send` (text on stdin) and `rex send-key`; workspace focus selects the Rex session; scroll is refused.
- The API stays `api: 2`; sessions gain an additive `source` field (`herdr` or `rex`), which the Session Key shows as `REX`.
- AGENTS.md: Herdr and Rex are the agent sources; iTerm2 and Rex are the terminals.

## Consequences

- Easier: agents in Rex reach the deck, banners and Conn like Herdr agents; Rex sessions created later appear without config changes.
- Harder: Ops depends on the `rex` CLI's JSON shapes, a preview product; a Rex upgrade may need fixture re-recording. A remote Rex server is not covered yet (Rex reaches other servers by `rex -S`; untested). Scrolling a Rex pane from a dial does nothing but alert. Ops cannot tell which Rex session the app has in front.
- Later work must honor: Ops never starts a Rex server; Rex input text never goes on a command line; Rex-specific behaviour stays in `src/rex/` and reaches the model only as `SessionEvent`s; recorded frames in `docs/fixtures/rex-*` stay the tests' source of truth.
- Amends AGENTS.md's "Herdr is the only agent source" and "Terminal is iTerm2" rules; ADR 0001's architecture otherwise stands.
