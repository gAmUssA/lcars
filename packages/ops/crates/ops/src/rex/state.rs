//! Ops's picture of one Rex server, built from `rex` CLI output and kept
//! current from its event stream. Pure: parsing and folding only, so the
//! recorded frames in `docs/fixtures/rex-*` drive the tests.
//!
//! Mapping (ADR 0004): a Rex session is a workspace, a Rex window a tab, a
//! terminal block a pane. A block's agent and state come from its root
//! program status record (OSC 7501); a block with no record is a shell.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::model::{extract_prompt, AgentState, Pane, Workspace};

/// The terminal block creator; other block kinds hold no programs.
pub const TERMINAL: &str = "com.superlogical.terminal";

/// A block's root program status record: what the program says it is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    pub state: String,
    /// What a blocked program waits for: `permission`, `question` or `auth`.
    pub kind: Option<String>,
    /// `effective_app`, else `app`: `claude-code`, `codex`, `cargo`, …
    pub app: Option<String>,
    pub msg: Option<String>,
    /// When the report arrived (RFC 3339, server clock); identifies a done.
    pub updated_at: Option<String>,
}

impl Status {
    /// A finished record (`done` or `error`) that waits to be looked at.
    pub fn finished(&self) -> bool {
        self.state == "done" || self.state == "error"
    }
}

/// How long a Rex `done` reads as done when nobody looks at it. Rex keeps the
/// record until the agent reports again, which can be days.
pub const DONE_FRESH_MS: u64 = 12 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    pub id: String,
    pub window_id: String,
    pub status: Option<Status>,
    pub title: Option<String>,
    pub cwd: Option<String>,
    /// The question read from the screen of a blocked agent that sent no `msg`.
    pub screen_prompt: Option<String>,
    /// `updated_at` of the done report the operator has seen: focused from the
    /// deck, or focus moved onto the block in Rex. A newer done shows again.
    pub seen: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Session {
    pub id: String,
    pub label: String,
    pub active_window: Option<String>,
    /// Window id → its focused block.
    pub focused: BTreeMap<String, String>,
    /// Terminal blocks in layout order.
    pub blocks: Vec<Block>,
}

/// One event from `rex events --all --json`, reduced to what Ops uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    SessionCreated {
        session: String,
        label: String,
    },
    SessionDestroyed {
        session: String,
    },
    /// The session's windows, blocks, labels or focus changed: read it again.
    SessionChanged {
        session: String,
    },
    /// The root status record was replaced, or removed (`None`).
    Status {
        session: String,
        block: String,
        status: Option<Status>,
    },
    Title {
        session: String,
        block: String,
        title: String,
    },
    Cwd {
        session: String,
        block: String,
        cwd: String,
    },
}

/// What folding an event asks of the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    Changed,
    /// The picture of this session is stale; snapshot it again.
    Resnapshot(String),
}

/// Rex's session list (`rex ls --json`), in Rex's order: `(id, label)`.
pub fn parse_sessions(value: &Value) -> Vec<(String, String)> {
    value["sessions"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|s| {
                    let id = s["session_id"].as_str()?;
                    let label = s["label"].as_str().unwrap_or(id);
                    Some((id.to_string(), label.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

/// The root record from a `program_status` result (`{"records": [...]}`;
/// Rex encodes an empty list as `{}`).
pub fn root_status(value: &Value) -> Option<Status> {
    value["records"]
        .as_array()?
        .iter()
        .find(|r| r["id"].as_str().is_none_or(str::is_empty))
        .and_then(parse_record)
}

fn parse_record(record: &Value) -> Option<Status> {
    let state = record["state"].as_str()?;
    Some(Status {
        state: state.to_string(),
        kind: text(&record["kind"]),
        app: text(&record["effective_app"]).or_else(|| text(&record["app"])),
        msg: text(&record["msg"]),
        updated_at: text(&record["updated_at"]),
    })
}

/// A working directory from `process` (`foreground.cwd`, else the child's).
fn process_cwd(value: &Value) -> Option<String> {
    text(&value["foreground"]["cwd"]).or_else(|| text(&value["child"]["cwd"]))
}

/// `pwd_changed` sends a `file://host/path` URL; keep the path.
fn url_path(pwd: &str) -> String {
    match pwd.strip_prefix("file://") {
        Some(rest) => rest.find('/').map_or(rest, |i| &rest[i..]).to_string(),
        None => pwd.to_string(),
    }
}

/// Parse the snapshot script's result (`{"view": session.view, "blocks":
/// {block_id: {program_status, title, process}}}`).
pub fn parse_snapshot(value: &Value) -> Option<Session> {
    let view = &value["view"];
    let id = view["session_id"].as_str()?.to_string();
    let mut session = Session {
        label: view["label"].as_str().unwrap_or(&id).to_string(),
        id,
        active_window: text(&view["active_window_id"]),
        ..Session::default()
    };
    let extras = &value["blocks"];
    for window in view["windows"].as_array().into_iter().flatten() {
        let Some(window_id) = window["window_id"].as_str() else {
            continue;
        };
        if let Some(focused) = window["focused_block_id"].as_str() {
            session
                .focused
                .insert(window_id.to_string(), focused.to_string());
        }
        for layer in window["layers"].as_array().into_iter().flatten() {
            for block in layer["blocks"].as_array().into_iter().flatten() {
                if block["creator_name"].as_str() != Some(TERMINAL) {
                    continue;
                }
                let Some(block_id) = block["block_id"].as_str() else {
                    continue;
                };
                let extra = &extras[block_id];
                session.blocks.push(Block {
                    id: block_id.to_string(),
                    window_id: window_id.to_string(),
                    status: root_status(&extra["program_status"]),
                    title: text(&extra["title"]["title"]),
                    cwd: process_cwd(&extra["process"]),
                    screen_prompt: None,
                    seen: None,
                });
            }
        }
    }
    Some(session)
}

/// Reduce one line of `rex events --all --json`. `None` for events Ops
/// ignores (clients, keymaps, other block events, non-root status records).
pub fn parse_event(line: &str) -> Option<Event> {
    let event: Value = serde_json::from_str(line).ok()?;
    let payload = &event["payload"];
    match event["type"].as_str()? {
        "session_created" => Some(Event::SessionCreated {
            session: payload["session"]["session_id"].as_str()?.to_string(),
            label: payload["session"]["label"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        }),
        "session_destroyed" => Some(Event::SessionDestroyed {
            session: payload["session_id"].as_str()?.to_string(),
        }),
        "session_event" => {
            let session = payload["session_id"].as_str()?.to_string();
            let inner = &payload["event"];
            match inner["type"].as_str()? {
                "block_event" => block_event(session, &inner["payload"]),
                "window_created"
                | "window_closed"
                | "window_label_changed"
                | "active_window_changed"
                | "block_created"
                | "block_closed"
                | "session_label_changed"
                | "session_view_changed" => Some(Event::SessionChanged { session }),
                _ => None,
            }
        }
        _ => None,
    }
}

fn block_event(session: String, payload: &Value) -> Option<Event> {
    if payload["creator_name"].as_str() != Some(TERMINAL) {
        return None;
    }
    let block = payload["block_id"].as_str()?.to_string();
    let body = &payload["payload"];
    match payload["name"].as_str()? {
        "program_status_changed" if body["id"].as_str().is_none_or(str::is_empty) => {
            Some(Event::Status {
                session,
                block,
                status: parse_record(&body["record"]),
            })
        }
        "program_status_removed" => {
            let root = body["ids"]
                .as_array()
                .is_none_or(|ids| ids.iter().any(|id| id.as_str() == Some("")));
            root.then_some(Event::Status {
                session,
                block,
                status: None,
            })
        }
        "title_changed" => Some(Event::Title {
            session,
            block,
            title: body["title"].as_str().unwrap_or("").to_string(),
        }),
        "pwd_changed" => Some(Event::Cwd {
            session,
            block,
            cwd: url_path(body["pwd"].as_str()?),
        }),
        _ => None,
    }
}

/// Rex's app ids to the agent names Herdr and the plugin use.
pub fn agent_name(app: &str) -> String {
    match app {
        "claude-code" | "claude_code" => "claude".to_string(),
        other => other.to_ascii_lowercase(),
    }
}

/// Map an OSC 7501 state. `error` (failed and stopped) reads as `done`:
/// finished, waiting to be looked at. Unknown values are `idle` per the spec.
pub fn agent_state(state: &str) -> AgentState {
    match state {
        "working" => AgentState::Working,
        "blocked" => AgentState::Blocked,
        "done" | "error" => AgentState::Done,
        _ => AgentState::Idle,
    }
}

/// Drop a leading status glyph agents put in terminal titles (`✳ Task`).
pub fn strip_title(title: &str) -> Option<String> {
    let trimmed = title.trim();
    let mut chars = trimmed.chars();
    let stripped = match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if !first.is_alphanumeric() && second.is_whitespace() => {
            chars.as_str().trim()
        }
        _ => trimmed,
    };
    (!stripped.is_empty()).then(|| stripped.to_string())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// Sessions in Rex's order.
    pub sessions: Vec<Session>,
}

impl State {
    /// Put a fresh snapshot in place, keeping the session's position. What
    /// Ops learned about a block (seen done, screen question) carries over,
    /// and focus moving onto a finished block marks its done seen.
    pub fn put(&mut self, mut session: Session) -> bool {
        let Some(slot) = self.sessions.iter_mut().find(|s| s.id == session.id) else {
            self.sessions.push(session);
            return true;
        };
        let old = std::mem::take(slot);
        let focused_now: Vec<String> = session
            .blocks
            .iter()
            .filter(|b| session.is_focused(b))
            .map(|b| b.id.clone())
            .collect();
        for block in &mut session.blocks {
            if let Some(prev) = old.blocks.iter().find(|b| b.id == block.id) {
                block.seen = prev.seen.clone();
                if block.status == prev.status {
                    block.screen_prompt = prev.screen_prompt.clone();
                }
                if focused_now.contains(&block.id) && !old.is_focused(prev) {
                    block.mark_seen();
                }
            }
        }
        let changed = old != session;
        *slot = session;
        changed
    }

    /// The deck focused this block: its current done counts as seen.
    pub fn mark_seen(&mut self, session: &str, block: &str) -> bool {
        self.block_mut(session, block).is_some_and(Block::mark_seen)
    }

    /// When the next unseen done turns stale (unix ms), if any is fresh now.
    pub fn next_expiry(&self, now_ms: u64) -> Option<u64> {
        self.sessions
            .iter()
            .flat_map(|s| &s.blocks)
            .filter_map(|b| b.unseen_done_at())
            .map(|at| at + DONE_FRESH_MS)
            .filter(|expiry| *expiry > now_ms)
            .min()
    }

    fn block_mut(&mut self, session: &str, block: &str) -> Option<&mut Block> {
        self.sessions
            .iter_mut()
            .find(|s| s.id == session)?
            .blocks
            .iter_mut()
            .find(|b| b.id == block)
    }

    pub fn apply(&mut self, event: Event) -> Effect {
        match event {
            Event::SessionCreated { session, label } => {
                self.put(Session {
                    id: session.clone(),
                    label,
                    ..Session::default()
                });
                Effect::Resnapshot(session)
            }
            Event::SessionDestroyed { session } => {
                let before = self.sessions.len();
                self.sessions.retain(|s| s.id != session);
                if self.sessions.len() == before {
                    Effect::Nothing
                } else {
                    Effect::Changed
                }
            }
            Event::SessionChanged { session } => Effect::Resnapshot(session),
            Event::Status {
                session,
                block,
                status,
            } => match self.block_mut(&session, &block) {
                Some(b) if b.status == status => Effect::Nothing,
                Some(b) => {
                    if status.as_ref().map(|s| s.state.as_str()) != Some("blocked") {
                        b.screen_prompt = None;
                    }
                    b.status = status;
                    Effect::Changed
                }
                None => Effect::Resnapshot(session),
            },
            Event::Title {
                session,
                block,
                title,
            } => {
                let title = (!title.is_empty()).then_some(title);
                match self.block_mut(&session, &block) {
                    Some(b) if b.title == title => Effect::Nothing,
                    Some(b) => {
                        b.title = title;
                        Effect::Changed
                    }
                    None => Effect::Resnapshot(session),
                }
            }
            Event::Cwd {
                session,
                block,
                cwd,
            } => match self.block_mut(&session, &block) {
                Some(b) if b.cwd.as_deref() == Some(cwd.as_str()) => Effect::Nothing,
                Some(b) => {
                    b.cwd = Some(cwd);
                    Effect::Changed
                }
                None => Effect::Resnapshot(session),
            },
        }
    }

    /// Blocked agents that sent no `msg` and have no question read yet:
    /// `(session, block)` pairs whose screen the caller should read.
    pub fn prompts_to_read(&self) -> Vec<(String, String)> {
        let mut wanted = Vec::new();
        for session in &self.sessions {
            for block in &session.blocks {
                let blocked = block
                    .status
                    .as_ref()
                    .is_some_and(|s| s.state == "blocked" && s.msg.is_none() && s.app.is_some());
                if blocked && block.screen_prompt.is_none() {
                    wanted.push((session.id.clone(), block.id.clone()));
                }
            }
        }
        wanted
    }

    /// Record the question read from a blocked block's screen.
    pub fn set_screen_prompt(&mut self, session: &str, block: &str, screen: &str) -> bool {
        let Some(b) = self.block_mut(session, block) else {
            return false;
        };
        let prompt = extract_prompt(screen);
        if b.screen_prompt == prompt {
            return false;
        }
        b.screen_prompt = prompt;
        true
    }

    /// The fleet's view of this Rex server at `now_ms`. Pane and workspace
    /// ids are left for the model to prefix with the Ops session name.
    pub fn fleet(&self, now_ms: u64) -> (Vec<Pane>, Vec<Workspace>) {
        let mut panes = Vec::new();
        let mut workspaces = Vec::new();
        for (index, session) in self.sessions.iter().enumerate() {
            let mut worst: Option<AgentState> = None;
            for block in &session.blocks {
                let pane = block_pane(session, block, now_ms);
                if pane.agent.is_some() && worst.is_none_or(|w| pane.state.urgency() < w.urgency())
                {
                    worst = Some(pane.state);
                }
                panes.push(pane);
            }
            workspaces.push(Workspace {
                id: String::new(),
                session: String::new(),
                workspace_id: session.id.clone(),
                number: index + 1,
                label: session.label.clone(),
                focused: false,
                pane_count: session.blocks.len(),
                state: worst.unwrap_or(AgentState::Unknown),
            });
        }
        (panes, workspaces)
    }
}

impl Session {
    /// The block holds focus in the session's active window.
    pub fn is_focused(&self, block: &Block) -> bool {
        self.active_window.as_deref() == Some(block.window_id.as_str())
            && self.focused.get(&block.window_id) == Some(&block.id)
    }
}

impl Block {
    fn mark_seen(&mut self) -> bool {
        let Some(status) = self.status.as_ref().filter(|s| s.finished()) else {
            return false;
        };
        if self.seen == status.updated_at {
            return false;
        }
        self.seen = status.updated_at.clone();
        true
    }

    /// Report time (unix ms) of a done nobody has seen yet.
    fn unseen_done_at(&self) -> Option<u64> {
        let status = self.status.as_ref().filter(|s| s.finished())?;
        if self.seen.is_some() && self.seen == status.updated_at {
            return None;
        }
        status.updated_at.as_deref().and_then(parse_rfc3339_ms)
    }

    /// Done reads as done only while unseen and younger than 12 hours. A done
    /// without a readable time counts as fresh until seen.
    fn done_is_fresh(&self, now_ms: u64) -> bool {
        let Some(status) = self.status.as_ref().filter(|s| s.finished()) else {
            return false;
        };
        if self.seen.is_some() && self.seen == status.updated_at {
            return false;
        }
        match status.updated_at.as_deref().and_then(parse_rfc3339_ms) {
            Some(at) => now_ms.saturating_sub(at) < DONE_FRESH_MS,
            None => true,
        }
    }
}

/// Unix milliseconds from an RFC 3339 timestamp as Rex writes it
/// (`2026-11-18T14:53:13.033247-05:00`, or `Z`).
pub fn parse_rfc3339_ms(text: &str) -> Option<u64> {
    let (date, rest) = text.split_once('T')?;
    let mut ymd = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (ymd.next()??, ymd.next()??, ymd.next()??);
    let (time, offset_s) = if let Some(t) = rest.strip_suffix('Z') {
        (t, 0)
    } else {
        let at = rest.rfind(['+', '-'])?;
        let (t, off) = rest.split_at(at);
        let sign = if off.starts_with('-') { -1 } else { 1 };
        let mut hm = off[1..].split(':').map(|p| p.parse::<i64>().ok());
        (
            t,
            sign * (hm.next()?? * 3600 + hm.next().flatten().unwrap_or(0) * 60),
        )
    };
    let mut hms = time.split(':');
    let h: i64 = hms.next()?.parse().ok()?;
    let mi: i64 = hms.next()?.parse().ok()?;
    let sec: f64 = hms.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + h * 3600 + mi * 60 - offset_s;
    let ms = secs * 1000 + (sec * 1000.0).round() as i64;
    u64::try_from(ms).ok()
}

fn block_pane(session: &Session, block: &Block, now_ms: u64) -> Pane {
    let status = block.status.as_ref();
    let agent = status.and_then(|s| s.app.as_deref()).map(agent_name);
    let state = match status {
        Some(s) if agent.is_some() && s.finished() && !block.done_is_fresh(now_ms) => {
            AgentState::Idle
        }
        Some(s) if agent.is_some() => agent_state(&s.state),
        _ => AgentState::Unknown,
    };
    let msg = status.and_then(|s| s.msg.clone());
    let blocked = state == AgentState::Blocked;
    let focused = session.is_focused(block);
    Pane {
        id: String::new(),
        session: String::new(),
        workspace_id: session.id.clone(),
        tab_id: block.window_id.clone(),
        pane_id: block.id.clone(),
        agent,
        name: None,
        state,
        title: block.title.as_deref().and_then(strip_title),
        cwd: block.cwd.clone(),
        model: None,
        summary: if blocked { None } else { msg.clone() },
        focused,
        seq: 0,
        updated_at_ms: 0,
        pending_prompt: if blocked {
            msg.or_else(|| block.screen_prompt.clone())
        } else {
            None
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVENTS: &str = include_str!("../../../../../../docs/fixtures/rex-events-probe.jsonl");
    const SNAPSHOT: &str = include_str!("../../../../../../docs/fixtures/rex-snapshot-probe.json");
    const BLOCKED_SCREEN: &str =
        include_str!("../../../../../../docs/fixtures/rex-capture-blocked.txt");

    /// The fixtures were recorded on 2026-11-28 around 15:25 EST.
    fn fixture_now() -> u64 {
        parse_rfc3339_ms("2026-11-28T15:30:00-05:00").unwrap()
    }

    fn snapshot() -> Session {
        parse_snapshot(&serde_json::from_str(SNAPSHOT).unwrap()).expect("fixture snapshot parses")
    }

    #[test]
    fn snapshot_maps_terminal_blocks_to_panes() {
        let session = snapshot();
        assert_eq!(session.label, "lcars-probe");
        assert_eq!(session.blocks.len(), 2);
        let mut state = State::default();
        state.put(session);
        let (panes, workspaces) = state.fleet(fixture_now());
        assert_eq!(workspaces.len(), 1);
        assert_eq!(workspaces[0].label, "lcars-probe");
        assert_eq!(workspaces[0].number, 1);
        assert_eq!(workspaces[0].pane_count, 2);
        let agent = panes
            .iter()
            .find(|p| p.agent.is_some())
            .expect("one agent pane");
        assert_eq!(agent.agent.as_deref(), Some("claude"));
        assert_eq!(agent.state, AgentState::Blocked);
        assert_eq!(agent.title.as_deref(), Some("Probe the deck"));
        assert_eq!(
            agent.pending_prompt.as_deref(),
            Some("Which colour do you prefer?")
        );
        assert_eq!(agent.cwd.as_deref(), Some("/Users/me/projects/demo"));
        assert_eq!(workspaces[0].state, AgentState::Blocked);
        let shell = panes
            .iter()
            .find(|p| p.agent.is_none())
            .expect("one shell pane");
        assert_eq!(shell.state, AgentState::Unknown);
    }

    #[test]
    fn recorded_stream_reduces_to_the_events_ops_uses() {
        let events: Vec<Event> = EVENTS.lines().filter_map(parse_event).collect();
        let created = events
            .iter()
            .filter(|e| matches!(e, Event::SessionCreated { label, .. } if label == "lcars-probe"))
            .count();
        assert_eq!(created, 1);
        let states: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                Event::Status {
                    status: Some(s), ..
                } => Some(s.state.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(states, ["working", "blocked", "done", "idle"]);
        assert!(events.iter().any(
            |e| matches!(e, Event::Title { title, .. } if title == "\u{2733} Probe the deck")
        ));
        assert!(matches!(
            events.last(),
            Some(Event::SessionDestroyed { .. })
        ));
        // Client joins, process changes and owner changes are not Ops's business.
        assert!(EVENTS.lines().count() > events.len());
    }

    #[test]
    fn folding_the_recorded_stream_tracks_the_agent_through_its_turn() {
        let mut state = State::default();
        let mut seen = Vec::new();
        let mut resnapshots = 0;
        for event in EVENTS.lines().filter_map(parse_event) {
            match state.apply(event) {
                // The client would snapshot here; give it the block the
                // stream is about so the status events land.
                Effect::Resnapshot(session) => {
                    resnapshots += 1;
                    let block_id = EVENTS
                        .lines()
                        .find_map(|l| match parse_event(l) {
                            Some(Event::Status { block, .. }) => Some(block),
                            _ => None,
                        })
                        .unwrap();
                    let known = state
                        .sessions
                        .iter()
                        .any(|s| s.id == session && s.blocks.iter().any(|b| b.id == block_id));
                    if !known {
                        state.put(Session {
                            id: session.clone(),
                            label: "lcars-probe".into(),
                            blocks: vec![Block {
                                id: block_id,
                                window_id: "window:w".into(),
                                ..Block::default()
                            }],
                            ..Session::default()
                        });
                    }
                }
                Effect::Changed => {
                    let (panes, _) = state.fleet(fixture_now());
                    if let Some(p) = panes.first() {
                        seen.push((p.agent.clone(), p.state, p.pending_prompt.clone()));
                    }
                }
                Effect::Nothing => {}
            }
        }
        assert!(resnapshots >= 1);
        assert_eq!(
            seen.iter()
                .filter(|(agent, ..)| agent.is_some())
                .map(|(_, s, _)| *s)
                .collect::<Vec<_>>(),
            [
                AgentState::Working,
                AgentState::Blocked,
                AgentState::Done,
                AgentState::Idle
            ]
        );
        assert!(seen.contains(&(
            Some("claude".into()),
            AgentState::Blocked,
            Some("Allow the probe?".into())
        )));
        // The last report came from codex in the same block.
        assert!(seen.iter().any(|(a, ..)| a.as_deref() == Some("codex")));
        // The session was destroyed at the end of the recording.
        assert!(state.sessions.is_empty());
    }

    #[test]
    fn a_blocked_agent_without_msg_gets_its_question_from_the_screen() {
        let mut session = snapshot();
        for block in &mut session.blocks {
            if let Some(status) = block.status.as_mut() {
                status.msg = None;
            }
        }
        let mut state = State::default();
        state.put(session);
        let wanted = state.prompts_to_read();
        assert_eq!(wanted.len(), 1);
        assert!(state.set_screen_prompt(&wanted[0].0, &wanted[0].1, BLOCKED_SCREEN));
        assert!(state.prompts_to_read().is_empty());
        let (panes, _) = state.fleet(fixture_now());
        let agent = panes.iter().find(|p| p.agent.is_some()).unwrap();
        assert_eq!(
            agent.pending_prompt.as_deref(),
            Some("Which colour do you prefer?")
        );
    }

    #[test]
    fn status_for_an_unknown_block_asks_for_a_snapshot() {
        let mut state = State::default();
        state.put(snapshot());
        let effect = state.apply(Event::Status {
            session: state.sessions[0].id.clone(),
            block: "block:new".into(),
            status: None,
        });
        assert_eq!(effect, Effect::Resnapshot(state.sessions[0].id.clone()));
        assert_eq!(
            state.apply(Event::SessionDestroyed {
                session: "session:other".into()
            }),
            Effect::Nothing
        );
    }

    #[test]
    fn non_root_records_and_other_creators_are_ignored() {
        let child = r#"{"type":"session_event","payload":{"session_id":"session:s","event":{"type":"block_event","payload":{"block_id":"block:b","creator_name":"com.superlogical.terminal","name":"program_status_changed","payload":{"id":"build/test","record":{"state":"working","updated_at":"2026-11-28T00:00:00Z"}}}}}}"#;
        assert_eq!(parse_event(child), None);
        let other = r#"{"type":"session_event","payload":{"session_id":"session:s","event":{"type":"block_event","payload":{"block_id":"block:b","creator_name":"com.superlogical.onboarding","name":"step_changed","payload":{}}}}}"#;
        assert_eq!(parse_event(other), None);
        let removed = r#"{"type":"session_event","payload":{"session_id":"session:s","event":{"type":"block_event","payload":{"block_id":"block:b","creator_name":"com.superlogical.terminal","name":"program_status_removed","payload":{"ids":[""],"reason":"prompt"}}}}}"#;
        assert_eq!(
            parse_event(removed),
            Some(Event::Status {
                session: "session:s".into(),
                block: "block:b".into(),
                status: None
            })
        );
    }

    #[test]
    fn names_states_titles_and_paths_follow_the_protocol() {
        assert_eq!(agent_name("claude-code"), "claude");
        assert_eq!(agent_name("Codex"), "codex");
        assert_eq!(agent_state("error"), AgentState::Done);
        assert_eq!(agent_state("teleporting"), AgentState::Idle);
        assert_eq!(
            strip_title("✳ Probe the deck").as_deref(),
            Some("Probe the deck")
        );
        assert_eq!(
            strip_title("Rex-teamlead prerequisites").as_deref(),
            Some("Rex-teamlead prerequisites")
        );
        assert_eq!(strip_title("  "), None);
        assert_eq!(url_path("file://studio/Users/me/src"), "/Users/me/src");
        assert_eq!(url_path("/plain"), "/plain");
        let ls = serde_json::json!({"sessions":[{"session_id":"session:a","label":"Tempus"},{"session_id":"session:b"}]});
        assert_eq!(
            parse_sessions(&ls),
            vec![
                ("session:a".to_string(), "Tempus".to_string()),
                ("session:b".to_string(), "session:b".to_string())
            ]
        );
        assert_eq!(root_status(&serde_json::json!({"records": {}})), None);
    }
    const DONE_AT: &str = "2026-11-18T14:53:13.033247-05:00";
    const DONE_AT_MS: u64 = 1_795_031_593_033;
    const HOUR: u64 = 60 * 60 * 1000;

    fn done_block(id: &str, window: &str, updated_at: &str) -> Block {
        Block {
            id: id.into(),
            window_id: window.into(),
            status: Some(Status {
                state: "done".into(),
                app: Some("claude-code".into()),
                msg: Some("Finished".into()),
                updated_at: Some(updated_at.into()),
                ..Status::default()
            }),
            ..Block::default()
        }
    }

    /// One Rex session with two windows; `front` is the active window.
    fn two_windows(front: &str, done_at: &str) -> Session {
        Session {
            id: "session:s".into(),
            label: "Tempus".into(),
            active_window: Some(front.into()),
            focused: [
                ("window:a".to_string(), "block:a".to_string()),
                ("window:b".to_string(), "block:b".to_string()),
            ]
            .into_iter()
            .collect(),
            blocks: vec![
                done_block("block:a", "window:a", done_at),
                done_block("block:b", "window:b", done_at),
            ],
        }
    }

    fn state_of(state: &State, block: &str, now: u64) -> AgentState {
        state
            .fleet(now)
            .0
            .into_iter()
            .find(|p| p.pane_id == block)
            .unwrap()
            .state
    }

    #[test]
    fn rex_timestamps_parse_to_unix_ms() {
        assert_eq!(parse_rfc3339_ms(DONE_AT), Some(DONE_AT_MS));
        assert_eq!(
            parse_rfc3339_ms("2026-11-28T20:25:33Z"),
            Some(1_795_897_533_000)
        );
        assert_eq!(
            parse_rfc3339_ms("2024-02-29T23:59:59.5+02:00"),
            Some(1_709_243_999_500)
        );
        assert_eq!(parse_rfc3339_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_rfc3339_ms("yesterday"), None);
        assert_eq!(parse_rfc3339_ms("2026-13-01T00:00:00Z"), None);
    }

    #[test]
    fn a_done_nobody_looks_at_turns_idle_after_twelve_hours() {
        let mut state = State::default();
        state.put(two_windows("window:a", DONE_AT));
        // block:b sits in a window that is not in front: never seen.
        assert_eq!(
            state_of(&state, "block:b", DONE_AT_MS + HOUR),
            AgentState::Done
        );
        assert_eq!(
            state.next_expiry(DONE_AT_MS + HOUR),
            Some(DONE_AT_MS + 12 * HOUR)
        );
        assert_eq!(
            state_of(&state, "block:b", DONE_AT_MS + 12 * HOUR + 1),
            AgentState::Idle
        );
        assert_eq!(state.next_expiry(DONE_AT_MS + 12 * HOUR + 1), None);
        // The workspace roll-up follows: nothing fresh is left.
        let (_, workspaces) = state.fleet(DONE_AT_MS + 13 * HOUR);
        assert_eq!(workspaces[0].state, AgentState::Idle);
    }

    #[test]
    fn a_deck_focus_marks_the_done_seen_until_the_agent_finishes_again() {
        let mut state = State::default();
        state.put(two_windows("window:a", DONE_AT));
        let now = DONE_AT_MS + HOUR;
        assert!(state.mark_seen("session:s", "block:b"));
        assert_eq!(state_of(&state, "block:b", now), AgentState::Idle);
        assert!(!state.mark_seen("session:s", "block:b"), "already seen");
        // A later turn reports done again: it shows until seen.
        let effect = state.apply(Event::Status {
            session: "session:s".into(),
            block: "block:b".into(),
            status: done_block("block:b", "window:b", "2026-11-18T16:00:00-05:00").status,
        });
        assert_eq!(effect, Effect::Changed);
        assert_eq!(state_of(&state, "block:b", now + HOUR), AgentState::Done);
        // Seen is only for finished records.
        assert!(!state.mark_seen("session:s", "block:missing"));
    }

    #[test]
    fn focus_moving_onto_a_finished_block_in_rex_marks_it_seen() {
        let mut state = State::default();
        let now = DONE_AT_MS + HOUR;
        // The done arrives while block:a already has focus: not a look, still done.
        state.put(two_windows("window:a", DONE_AT));
        assert_eq!(state_of(&state, "block:a", now), AgentState::Done);
        // Same picture again changes nothing.
        assert!(!state.put(two_windows("window:a", DONE_AT)));
        // The operator switches to window:b in Rex: block:b is seen, block:a is not.
        assert!(state.put(two_windows("window:b", DONE_AT)));
        assert_eq!(state_of(&state, "block:b", now), AgentState::Idle);
        assert_eq!(state_of(&state, "block:a", now), AgentState::Done);
        // Back to window:a: now block:a is seen too, and block:b stays seen.
        state.put(two_windows("window:a", DONE_AT));
        assert_eq!(state_of(&state, "block:a", now), AgentState::Idle);
        assert_eq!(state_of(&state, "block:b", now), AgentState::Idle);
    }
}
