//! Relays plugin actions to the session that owns the pane. Ops adds no
//! behaviour of its own here: a Herdr focus is Herdr's `agent.focus` or
//! `pane.focus`; a Rex focus is Rex's `session.select` plus `focus`, and
//! raising Rex.app (ADR 0004).

use std::collections::HashMap;

use anyhow::{anyhow, bail, Result};
use herdr_compat::api::schema::{
    AgentPromptParams, AgentSendKeysParams, AgentTarget, Method, PaneScrollParams,
    PaneSendKeysParams, PaneTarget, ResponseResult, WorkspaceTarget,
};

use crate::herdr::client::request_once;
use crate::herdr::transport::Transport;
use crate::model::{Pane, Workspace};
use crate::rex::cli::{raise_app, RexCli};
use crate::rex::client::SeenSender;

/// How actions reach one session.
#[derive(Debug, Clone)]
pub enum Backend {
    Herdr(Transport),
    Rex(RexBackend),
}

/// The Rex CLI, and the line to the Rex client that marks a focused pane's
/// done as seen (Rex itself keeps the record until the agent reports again).
#[derive(Debug, Clone)]
pub struct RexBackend {
    pub cli: RexCli,
    pub seen: SeenSender,
}

impl From<Transport> for Backend {
    fn from(transport: Transport) -> Self {
        Backend::Herdr(transport)
    }
}

pub struct ActionRelay {
    sessions: HashMap<String, Backend>,
}

impl ActionRelay {
    pub fn new<B: Into<Backend>>(sessions: HashMap<String, B>) -> Self {
        ActionRelay {
            sessions: sessions.into_iter().map(|(k, v)| (k, v.into())).collect(),
        }
    }

    /// Focus the pane behind `pane` on its session. Returns `true` when the
    /// pane is already on screen (Rex raises its own app); `false` leaves
    /// that to the caller. Herdr panes with a recognised agent go through
    /// `agent.focus` (which also marks the agent seen); plain shells through
    /// `pane.focus`.
    pub async fn focus(&self, pane: &Pane) -> Result<bool> {
        let transport = match self.backend(&pane.session)? {
            Backend::Rex(rex) => {
                rex.cli
                    .focus(&pane.workspace_id, Some(&pane.tab_id), Some(&pane.pane_id))
                    .await?;
                // A closed line means the client is reconnecting; it reads
                // the pane fresh, and the next focus marks it.
                let _ = rex
                    .seen
                    .send((pane.workspace_id.clone(), pane.pane_id.clone()));
                raise_app().await?;
                return Ok(true);
            }
            Backend::Herdr(transport) => transport,
        };
        let method = if pane.agent.is_some() {
            Method::AgentFocus(AgentTarget {
                target: pane.pane_id.clone(),
            })
        } else {
            Method::PaneFocus(PaneTarget {
                pane_id: pane.pane_id.clone(),
            })
        };
        let id = format!("ops:{}:focus:{}", pane.session, pane.pane_id);
        // Observed on Herdr 0.9.4: `agent.focus` answers with the focused
        // agent's `agent_info`, `pane.focus` with `ok`; accept either.
        match request_once(transport, id, method).await? {
            ResponseResult::Ok {}
            | ResponseResult::AgentInfo { .. }
            | ResponseResult::PaneInfo { .. } => Ok(false),
            other => bail!("focus on {} returned {other:?}", pane.id),
        }
    }

    /// Scroll the pane's terminal by `delta` rows (positive = up into
    /// scrollback). Herdr's `pane.scroll` takes an absolute offset, so read
    /// the current one first and clamp. Returns the offset applied.
    pub async fn scroll(&self, pane: &Pane, delta: i64) -> Result<u64> {
        let transport = match self.backend(&pane.session)? {
            Backend::Rex(_) => bail!(
                "scrolling is not supported for Rex panes yet; scroll {} in Rex itself",
                pane.id
            ),
            Backend::Herdr(transport) => transport,
        };
        let pane_id = pane.pane_id.clone();
        let id = format!("ops:{}:scroll:{}", pane.session, pane_id);
        let scroll = match request_once(
            transport,
            format!("{id}:get"),
            Method::PaneGet(PaneTarget {
                pane_id: pane_id.clone(),
            }),
        )
        .await?
        {
            ResponseResult::PaneInfo { pane } => pane.scroll,
            other => bail!("pane.get for {} returned {other:?}", pane.id),
        };
        let Some(scroll) = scroll else {
            bail!(
                "pane {} reports no scroll state; nothing to scroll",
                pane.id
            );
        };
        let target = (scroll.offset_from_bottom as i64 + delta)
            .clamp(0, scroll.max_offset_from_bottom as i64) as u64;
        if target == scroll.offset_from_bottom {
            return Ok(target);
        }
        match request_once(
            transport,
            id,
            Method::PaneScroll(PaneScrollParams {
                pane_id,
                offset_from_bottom: target,
            }),
        )
        .await?
        {
            ResponseResult::Ok {} | ResponseResult::PaneInfo { .. } => Ok(target),
            other => bail!("pane.scroll on {} returned {other:?}", pane.id),
        }
    }

    /// Submit `text` plus Enter to the agent in the pane (Herdr `agent.prompt`,
    /// no wait). Herdr refuses with `agent_blocked` while an approval dialog is
    /// open, which is the behaviour Conn relies on.
    pub async fn prompt(&self, pane: &Pane, text: &str) -> Result<()> {
        if pane.agent.is_none() {
            bail!("{} has no agent to prompt", pane.id);
        }
        if text.trim().is_empty() {
            bail!("refusing to send an empty prompt to {}", pane.id);
        }
        let transport = match self.backend(&pane.session)? {
            Backend::Rex(rex) => {
                return rex
                    .cli
                    .prompt(&pane.workspace_id, &pane.pane_id, text)
                    .await
            }
            Backend::Herdr(transport) => transport,
        };
        let id = format!("ops:{}:prompt:{}", pane.session, pane.pane_id);
        match request_once(
            transport,
            id,
            Method::AgentPrompt(AgentPromptParams {
                target: pane.pane_id.clone(),
                text: text.to_string(),
                wait: None,
            }),
        )
        .await?
        {
            ResponseResult::Ok {} | ResponseResult::AgentPrompted { .. } => Ok(()),
            other => bail!("agent.prompt on {} returned {other:?}", pane.id),
        }
    }

    /// Send logical key presses (`enter`, `esc`, `y`, `ctrl+c`, …) to the pane.
    /// Herdr validates the key names before writing anything. Which keys mean
    /// "approve" is the plugin's decision (Conn), not Ops's.
    pub async fn send_keys(&self, pane: &Pane, keys: &[String]) -> Result<()> {
        if keys.is_empty() {
            bail!("send_keys for {} needs at least one key", pane.id);
        }
        let transport = match self.backend(&pane.session)? {
            Backend::Rex(rex) => {
                return rex
                    .cli
                    .send_keys(&pane.workspace_id, &pane.pane_id, keys)
                    .await
            }
            Backend::Herdr(transport) => transport,
        };
        let id = format!("ops:{}:keys:{}", pane.session, pane.pane_id);
        let method = if pane.agent.is_some() {
            Method::AgentSendKeys(AgentSendKeysParams {
                target: pane.pane_id.clone(),
                keys: keys.to_vec(),
            })
        } else {
            Method::PaneSendKeys(PaneSendKeysParams {
                pane_id: pane.pane_id.clone(),
                keys: keys.to_vec(),
            })
        };
        match request_once(transport, id, method).await? {
            ResponseResult::Ok {}
            | ResponseResult::AgentInfo { .. }
            | ResponseResult::PaneInfo { .. } => Ok(()),
            other => bail!("send_keys on {} returned {other:?}", pane.id),
        }
    }

    /// Switch the session's UI to `workspace`: Herdr's workspace, or the Rex
    /// session shown in Rex.app. Returns true when Ops already put it on
    /// screen (Rex), so the plugin must not raise another terminal over it.
    pub async fn focus_workspace(&self, workspace: &Workspace) -> Result<bool> {
        let transport = match self.backend(&workspace.session)? {
            Backend::Rex(rex) => {
                rex.cli.focus(&workspace.workspace_id, None, None).await?;
                raise_app().await?;
                return Ok(true);
            }
            Backend::Herdr(transport) => transport,
        };
        let id = format!("ops:{}:ws:{}", workspace.session, workspace.workspace_id);
        match request_once(
            transport,
            id,
            Method::WorkspaceFocus(WorkspaceTarget {
                workspace_id: workspace.workspace_id.clone(),
            }),
        )
        .await?
        {
            ResponseResult::Ok {} | ResponseResult::WorkspaceInfo { .. } => Ok(false),
            other => bail!("workspace.focus on {} returned {other:?}", workspace.id),
        }
    }

    fn backend(&self, session: &str) -> Result<&Backend> {
        self.sessions.get(session).ok_or_else(|| {
            anyhow!("session `{session}` is not configured in ops.toml — the deck's view is stale")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AgentState;
    use std::path::PathBuf;

    fn rex_pane() -> Pane {
        Pane {
            id: "rex/block:a".into(),
            session: "rex".into(),
            workspace_id: "session:r1".into(),
            tab_id: "window:w1".into(),
            pane_id: "block:a".into(),
            agent: Some("claude".into()),
            name: None,
            state: AgentState::Working,
            title: None,
            cwd: None,
            model: None,
            summary: None,
            focused: false,
            seq: 0,
            updated_at_ms: 0,
            pending_prompt: None,
        }
    }

    #[tokio::test]
    async fn rex_panes_refuse_scroll_and_unknown_sessions_name_the_fix() {
        let mut sessions = HashMap::new();
        sessions.insert(
            "rex".to_string(),
            Backend::Rex(RexBackend {
                cli: RexCli::new(PathBuf::from("/nonexistent/rex")),
                seen: tokio::sync::mpsc::unbounded_channel().0,
            }),
        );
        let relay = ActionRelay::new(sessions);
        let err = relay.scroll(&rex_pane(), 3).await.unwrap_err();
        assert!(
            err.to_string().contains("not supported for Rex panes"),
            "{err}"
        );
        let mut stray = rex_pane();
        stray.session = "gone".into();
        let err = relay
            .send_keys(&stray, &["enter".into()])
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("not configured in ops.toml"),
            "{err}"
        );
        // A Rex call reaches the rex command, which here is missing.
        let err = relay
            .send_keys(&rex_pane(), &["enter".into()])
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains("set `rex`"), "{err:#}");
    }
}
