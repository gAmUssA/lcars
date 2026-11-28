//! One Rex server as an Ops session: snapshot every Rex session, then follow
//! `rex events --all --json` and hand the model the whole pane list whenever
//! it changes. Reconnects with backoff when Rex goes away; never starts it.

use std::collections::BTreeSet;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use super::cli::RexCli;
use super::state::{parse_event, Effect, State};
use crate::model::SessionEvent;

/// Events in a burst arrive within this of each other; the client folds a
/// burst before re-reading the sessions it touched.
pub const QUIET: Duration = Duration::from_millis(150);
const BACKOFF_START: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(30);

pub type SessionEventSender = mpsc::Sender<(String, SessionEvent)>;

pub struct RexClient {
    name: String,
    cli: RexCli,
}

impl RexClient {
    pub fn new(name: String, cli: RexCli) -> Self {
        RexClient { name, cli }
    }

    pub async fn run(self, tx: SessionEventSender) {
        let mut backoff = BACKOFF_START;
        loop {
            match self.connection(&tx, &mut backoff).await {
                Ok(()) => return, // the merge went away
                Err(err) => {
                    let message = format!("{err:#}");
                    warn!(session = %self.name, error = %message, "rex connection lost");
                    if tx
                        .send((
                            self.name.clone(),
                            SessionEvent::Disconnected { error: message },
                        ))
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            }
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(BACKOFF_MAX);
        }
    }

    async fn send(&self, tx: &SessionEventSender, event: SessionEvent) -> bool {
        tx.send((self.name.clone(), event)).await.is_ok()
    }

    async fn publish(&self, tx: &SessionEventSender, state: &State) -> bool {
        let (panes, workspaces) = state.fleet();
        self.send(tx, SessionEvent::Replace { panes, workspaces })
            .await
    }

    /// Read the screens of blocked agents that sent no question. Returns
    /// whether any question changed.
    async fn read_prompts(&self, state: &mut State) -> bool {
        let mut changed = false;
        for (session, block) in state.prompts_to_read() {
            match self.cli.capture(&session, &block).await {
                Ok(screen) => changed |= state.set_screen_prompt(&session, &block, &screen),
                Err(err) => {
                    debug!(session = %self.name, %block, error = %format!("{err:#}"), "screen read failed")
                }
            }
        }
        changed
    }

    async fn resnapshot(&self, state: &mut State, rex_session: &str) -> Result<bool> {
        match self.cli.snapshot(rex_session).await? {
            Some(session) => Ok(state.put(session)),
            None => {
                let before = state.sessions.len();
                state.sessions.retain(|s| s.id != rex_session);
                Ok(state.sessions.len() != before)
            }
        }
    }

    async fn connection(&self, tx: &SessionEventSender, backoff: &mut Duration) -> Result<()> {
        let version = self.cli.version().await?;
        // Start the stream before the snapshot so no change falls between them.
        let mut child = self.cli.events()?;
        let stdout = child.stdout.take().context("rex events has no stdout")?;
        let mut lines = BufReader::new(stdout).lines();

        let mut state = State::default();
        for (id, _label) in self.cli.sessions().await? {
            if let Some(session) = self.cli.snapshot(&id).await? {
                state.put(session);
            }
        }
        self.read_prompts(&mut state).await;
        if !self
            .send(
                tx,
                SessionEvent::Connected {
                    version,
                    protocol: None,
                },
            )
            .await
            || !self.publish(tx, &state).await
        {
            return Ok(());
        }
        *backoff = BACKOFF_START;

        let mut dirty: BTreeSet<String> = BTreeSet::new();
        let mut changed = false;
        loop {
            let next = if dirty.is_empty() && !changed {
                lines.next_line().await.map(Some)
            } else {
                match tokio::time::timeout(QUIET, lines.next_line()).await {
                    Ok(line) => line.map(Some),
                    Err(_) => Ok(None), // quiet: settle the burst
                }
            };
            match next.context("reading the Rex event stream")? {
                Some(Some(line)) => {
                    if let Some(event) = parse_event(&line) {
                        match state.apply(event) {
                            Effect::Nothing => {}
                            Effect::Changed => changed = true,
                            Effect::Resnapshot(session) => {
                                dirty.insert(session);
                            }
                        }
                    }
                }
                Some(None) => bail!("the Rex event stream closed — is Rex still running?"),
                None => {
                    for session in std::mem::take(&mut dirty) {
                        changed |= self.resnapshot(&mut state, &session).await?;
                    }
                    changed |= self.read_prompts(&mut state).await;
                    if std::mem::take(&mut changed) && !self.publish(tx, &state).await {
                        return Ok(());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AgentState;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    const SNAPSHOT: &str = include_str!("../../../../../../docs/fixtures/rex-snapshot-probe.json");

    /// A stand-in `rex` that answers from files: the version, the session
    /// list, the snapshot fixture, and an event stream that ends.
    fn fake_rex(test: &str, events: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ops-fake-rex-client-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
        let session = snapshot["view"]["session_id"].as_str().unwrap();
        std::fs::write(dir.join("snapshot.json"), SNAPSHOT).unwrap();
        std::fs::write(dir.join("events.jsonl"), events).unwrap();
        std::fs::write(
            dir.join("ls.json"),
            format!(r#"{{"sessions":[{{"session_id":"{session}","label":"lcars-probe"}}]}}"#),
        )
        .unwrap();
        let script = dir.join("rex");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nd='{dir}'\ncase \"$2\" in\n  api) printf '%s' '{{\"rex_version\":\"0.1.0-test\"}}' ;;\n  ls) cat \"$d/ls.json\" ;;\n  do) cat \"$d/snapshot.json\" ;;\n  events) cat \"$d/events.jsonl\"; sleep 1 ;;\n  capture) printf 'Proceed?\\n' ;;\n  *) exit 2 ;;\nesac\n",
                dir = dir.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    fn agent_state(event: &SessionEvent) -> Option<AgentState> {
        match event {
            SessionEvent::Replace { panes, .. } => {
                panes.iter().find(|p| p.agent.is_some()).map(|p| p.state)
            }
            _ => None,
        }
    }

    #[tokio::test]
    async fn connects_publishes_follows_the_stream_and_reports_its_end() {
        let snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
        let session = snapshot["view"]["session_id"].as_str().unwrap();
        let block = snapshot["blocks"]
            .as_object()
            .unwrap()
            .iter()
            .find(|(_, v)| {
                v["program_status"]["records"]
                    .as_array()
                    .is_some_and(|r| !r.is_empty())
            })
            .map(|(k, _)| k.clone())
            .unwrap();
        let done = format!(
            r#"{{"type":"session_event","payload":{{"session_id":"{session}","event":{{"type":"block_event","payload":{{"block_id":"{block}","creator_name":"com.superlogical.terminal","name":"program_status_changed","payload":{{"id":"","record":{{"state":"done","app":"claude-code","effective_app":"claude-code","msg":"Painted","updated_at":"2026-11-28T15:30:00-05:00"}},"reason":"report"}}}}}}}}}}"#
        );
        let cli = RexCli::new(fake_rex("stream", &format!("{done}\n")));
        let (tx, mut rx) = mpsc::channel(16);
        let client = RexClient::new("rex".into(), cli);
        let task = tokio::spawn(async move {
            let mut backoff = BACKOFF_START;
            client.connection(&tx, &mut backoff).await
        });
        let mut seen = Vec::new();
        while let Some((name, event)) = rx.recv().await {
            assert_eq!(name, "rex");
            seen.push(event);
        }
        let ended = task.await.unwrap();
        assert!(
            matches!(&seen[0], SessionEvent::Connected { version, protocol: None } if version == "0.1.0-test")
        );
        assert_eq!(agent_state(&seen[1]), Some(AgentState::Blocked));
        assert_eq!(agent_state(seen.last().unwrap()), Some(AgentState::Done));
        let err = format!("{:#}", ended.unwrap_err());
        assert!(err.contains("event stream closed"), "{err}");
    }

    #[tokio::test]
    async fn no_rex_server_is_a_disconnect_with_the_fix() {
        let cli = RexCli::new(PathBuf::from("/usr/bin/false"));
        let (tx, mut rx) = mpsc::channel(4);
        let handle = tokio::spawn(RexClient::new("rex".into(), cli).run(tx));
        let (_, first) = rx.recv().await.unwrap();
        handle.abort();
        match first {
            SessionEvent::Disconnected { error } => assert!(error.contains("open Rex"), "{error}"),
            other => panic!("expected a disconnect, got {other:?}"),
        }
    }
}
