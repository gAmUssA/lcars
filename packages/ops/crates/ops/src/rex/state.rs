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
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    pub id: String,
    pub window_id: String,
    pub status: Option<Status>,
    pub title: Option<String>,
    pub cwd: Option<String>,
    /// The question read from the screen of a blocked agent that sent no `msg`.
    pub screen_prompt: Option<String>,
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
    /// Put a fresh snapshot in place, keeping the session's position.
    pub fn put(&mut self, session: Session) -> bool {
        match self.sessions.iter_mut().find(|s| s.id == session.id) {
            Some(slot) if *slot == session => false,
            Some(slot) => {
                *slot = session;
                true
            }
            None => {
                self.sessions.push(session);
                true
            }
        }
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

    /// The fleet's view of this Rex server. Pane and workspace ids are left
    /// for the model to prefix with the Ops session name.
    pub fn fleet(&self) -> (Vec<Pane>, Vec<Workspace>) {
        let mut panes = Vec::new();
        let mut workspaces = Vec::new();
        for (index, session) in self.sessions.iter().enumerate() {
            let mut worst: Option<AgentState> = None;
            for block in &session.blocks {
                let pane = block_pane(session, block);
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

fn block_pane(session: &Session, block: &Block) -> Pane {
    let status = block.status.as_ref();
    let agent = status.and_then(|s| s.app.as_deref()).map(agent_name);
    let state = match status {
        Some(s) if agent.is_some() => agent_state(&s.state),
        _ => AgentState::Unknown,
    };
    let msg = status.and_then(|s| s.msg.clone());
    let blocked = state == AgentState::Blocked;
    let focused = session.active_window.as_deref() == Some(block.window_id.as_str())
        && session.focused.get(&block.window_id) == Some(&block.id);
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
        let (panes, workspaces) = state.fleet();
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
                    let (panes, _) = state.fleet();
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
        let (panes, _) = state.fleet();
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
}
