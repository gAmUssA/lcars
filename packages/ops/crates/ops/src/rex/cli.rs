//! The `rex` command as Ops's way into a Rex server. Every call passes
//! `--autostart=false`: Ops reads the Rex server the user runs and never
//! starts one. Text sent to a terminal goes over stdin, so it never shows
//! in a process list.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};

use super::state::{parse_sessions, parse_snapshot, Session};

/// How long one non-streaming `rex` call may take.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// The snapshot script, run once per Rex session.
pub const SNAPSHOT_LUA: &str = include_str!("snapshot.lua");

/// Rex.app's bundle id, for raising it after a focus.
pub const REX_BUNDLE_ID: &str = "com.superlogical.rex";

#[derive(Debug, Clone)]
pub struct RexCli {
    binary: PathBuf,
    /// Another machine's Rex server, passed as `-S` (ADR 0005); `None` is
    /// this machine's.
    server: Option<String>,
}

impl RexCli {
    pub fn new(binary: PathBuf) -> Self {
        RexCli {
            binary,
            server: None,
        }
    }

    /// Talk to the Rex server at `server` (a `rex -S` address or host label).
    pub fn with_server(mut self, server: Option<String>) -> Self {
        self.server = server;
        self
    }

    pub fn is_remote(&self) -> bool {
        self.server.is_some()
    }

    pub fn describe(&self) -> String {
        match &self.server {
            Some(server) => format!("rex at {} -S {server}", self.binary.display()),
            None => format!("rex at {}", self.binary.display()),
        }
    }

    /// What to check when a call fails: the local server, or the remote one.
    fn check_hint(&self) -> String {
        match &self.server {
            Some(server) => format!(
                "check the server with `rex -S {server} whoami`, and `rex server status` on that machine for its tailnet endpoint"
            ),
            None => "open Rex, or check the server with `rex whoami`".to_string(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.binary);
        command.arg("--autostart=false");
        if let Some(server) = &self.server {
            command.arg("-S").arg(server);
        }
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }

    /// Run one call to completion; stdout on success.
    pub async fn run(&self, args: &[&str], input: Option<&str>) -> Result<String> {
        let mut command = self.command(args);
        if input.is_some() {
            command.stdin(Stdio::piped());
        }
        let mut child = command.spawn().map_err(|err| self.spawn_error(err))?;
        if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
            stdin.write_all(text.as_bytes()).await?;
        }
        let output = tokio::time::timeout(CALL_TIMEOUT, child.wait_with_output())
            .await
            .map_err(|_| {
                anyhow!(
                    "`rex {}` did not answer within {}s — {}",
                    args.first().unwrap_or(&""),
                    CALL_TIMEOUT.as_secs(),
                    self.check_hint()
                )
            })??;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!(
                "`rex {}` exited {}: {} — {}",
                args.first().unwrap_or(&""),
                output.status,
                stderr.trim().chars().take(300).collect::<String>(),
                self.check_hint()
            );
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub async fn json(&self, args: &[&str]) -> Result<Value> {
        let out = self.run(args, None).await?;
        serde_json::from_str(&out)
            .with_context(|| format!("`rex {}` returned non-JSON output", args.join(" ")))
    }

    fn spawn_error(&self, err: std::io::Error) -> anyhow::Error {
        anyhow!(
            "cannot run {} ({err}) — install Rex, or set `rex` in this [[sessions]] entry to its path",
            self.binary.display()
        )
    }

    /// The server's Rex version; fails when no server is running.
    pub async fn version(&self) -> Result<String> {
        let value = self.json(&["api", "call", "server.version"]).await?;
        Ok(value["rex_version"]
            .as_str()
            .unwrap_or("unknown")
            .to_string())
    }

    /// Rex sessions in Rex's order: `(id, label)`.
    pub async fn sessions(&self) -> Result<Vec<(String, String)>> {
        Ok(parse_sessions(&self.json(&["ls", "--json"]).await?))
    }

    /// One read of a Rex session; `None` when it vanished meanwhile.
    pub async fn snapshot(&self, session: &str) -> Result<Option<Session>> {
        match self.json(&["do", "-s", session, "-e", SNAPSHOT_LUA]).await {
            Ok(value) => Ok(parse_snapshot(&value)),
            Err(err) if vanished(&err) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// The visible screen of a block.
    pub async fn capture(&self, session: &str, block: &str) -> Result<String> {
        self.run(&["capture", "-s", session, "-b", block, "--trim"], None)
            .await
    }

    /// Start `rex events --all --json`: every session's events, one JSON object per line.
    pub fn events(&self) -> Result<Child> {
        self.command(&["events", "--all", "--json"])
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| self.spawn_error(err))
    }

    /// Type `text` into a block, then press Enter.
    pub async fn prompt(&self, session: &str, block: &str, text: &str) -> Result<()> {
        self.run(&["send", "-s", session, "-b", block], Some(text))
            .await?;
        self.send_keys(session, block, &["enter".to_string()]).await
    }

    /// Press keys in a block, in Rex's key syntax (`enter`, `escape`, `ctrl+c`).
    pub async fn send_keys(&self, session: &str, block: &str, keys: &[String]) -> Result<()> {
        let mut args = vec!["send-key", "-s", session, "-b", block];
        args.extend(keys.iter().map(|k| rex_key(k)));
        self.run(&args, None).await.map(|_| ())
    }

    /// This machine's Rex.app among the server's clients: the one app client
    /// connected over the unix socket. Other machines' Rex.app attach over
    /// the tailnet. `None` when there is not exactly one.
    async fn local_app_client(&self) -> Option<String> {
        match self.json(&["client", "ls", "--json"]).await {
            Ok(value) => local_app_client(&value),
            Err(err) => {
                tracing::warn!(error = %format!("{err:#}"), "rex client ls failed");
                None
            }
        }
    }

    /// Show a Rex session (and window) in the Rex app, then focus the block.
    /// On this machine's server the select goes to this machine's Rex.app
    /// (`-C`), never to another machine's attached to the same server; with
    /// no such app it is skipped. On a remote server the app client is the
    /// one `rex do` picks when exactly one is connected. A failed or skipped
    /// select is logged and the block focus still runs.
    pub async fn focus(
        &self,
        session: &str,
        window: Option<&str>,
        block: Option<&str>,
    ) -> Result<()> {
        let client = if self.is_remote() {
            None
        } else {
            match self.local_app_client().await {
                Some(client) => Some(client),
                None => {
                    let Some(block) = block else {
                        bail!("no single Rex.app on this machine is connected to Rex — open Rex, or check `rex client ls`");
                    };
                    tracing::warn!("no single Rex.app on this machine is connected to Rex; focusing the block only");
                    self.run(&["focus", "-s", session, block], None).await?;
                    return Ok(());
                }
            }
        };
        let session_arg = format!("session_id={session}");
        let window_arg = window.map(|w| format!("window_id={w}"));
        let mut args = vec!["do"];
        if let Some(client) = client.as_deref() {
            args.extend(["-C", client]);
        }
        args.extend(["session.select", session_arg.as_str()]);
        if let Some(arg) = window_arg.as_deref() {
            args.push(arg);
        }
        match self.run(&args, None).await {
            Ok(_) => {}
            // A remote server may have no app client, or several (its own
            // machine's and this one's); the block focus below still lands.
            Err(err) if block.is_some() => {
                tracing::warn!(error = %format!("{err:#}"), "rex session.select failed; focusing the block only");
            }
            Err(err) => return Err(err),
        }
        if let Some(block) = block {
            self.run(&["focus", "-s", session, block], None).await?;
        }
        Ok(())
    }
}

/// The id of the one connected app client on the unix socket in
/// `rex client ls --json`, or `None` when there is not exactly one.
fn local_app_client(value: &Value) -> Option<String> {
    let mut local = value["clients"]
        .as_array()?
        .iter()
        .filter(|c| {
            c["info"]["kind"] == "app"
                && c["principal"]["transport"] == "unix"
                && c["connection_state"] == "connected"
        })
        .filter_map(|c| c["client_id"].as_str());
    match (local.next(), local.next()) {
        (Some(id), None) => Some(id.to_string()),
        _ => None,
    }
}

/// Whether a failed call means its Rex session (or block) is gone. Rex has
/// said `not_found` and `session target "…" not found`.
fn vanished(err: &anyhow::Error) -> bool {
    let text = format!("{err:#}");
    text.contains("not_found") || text.contains("\" not found")
}

/// Herdr's logical key names to Rex's key syntax.
fn rex_key(key: &str) -> &str {
    match key {
        "esc" => "escape",
        "return" => "enter",
        other => other,
    }
}

/// Bring Rex.app to the front.
pub async fn raise_app() -> Result<()> {
    let status = Command::new("open")
        .args(["-b", REX_BUNDLE_ID])
        .status()
        .await
        .context("cannot run `open`")?;
    if !status.success() {
        bail!("`open -b {REX_BUNDLE_ID}` exited {status} — is Rex.app installed?");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herdr_key_names_become_rex_key_names() {
        assert_eq!(rex_key("esc"), "escape");
        assert_eq!(rex_key("enter"), "enter");
        assert_eq!(rex_key("ctrl+c"), "ctrl+c");
    }

    #[tokio::test]
    async fn a_missing_binary_names_the_config_fix() {
        let cli = RexCli::new(PathBuf::from("/nonexistent/rex"));
        let err = cli.version().await.unwrap_err();
        assert!(format!("{err:#}").contains("set `rex`"), "{err:#}");
    }

    #[tokio::test]
    async fn a_failing_call_reports_the_exit_and_the_fix() {
        // `false` stands in for a rex that cannot reach its server.
        let cli = RexCli::new(PathBuf::from("/usr/bin/false"));
        let err = cli.sessions().await.unwrap_err();
        let text = format!("{err:#}");
        assert!(text.contains("exited"), "{text}");
        assert!(text.contains("open Rex"), "{text}");
    }

    /// A stand-in `rex` that appends its argv and stdin to a log, and prints
    /// `reply` as its answer. Built in a fresh directory per test.
    fn fake_rex(test: &str, reply: &str) -> (RexCli, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ops-fake-rex-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("calls.log");
        let script = dir.join("rex");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf 'argv:%s\\n' \"$*\" >> '{log}'\nif [ ! -t 0 ]; then printf 'stdin:%s\\n' \"$(cat)\" >> '{log}'; fi\nprintf '%s' '{reply}'\n",
                log = log.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (RexCli::new(script), log)
    }

    #[tokio::test]
    async fn a_prompt_types_over_stdin_then_presses_enter() {
        let (cli, log) = fake_rex("prompt", "");
        cli.prompt("session:s", "block:b", "/effort high")
            .await
            .unwrap();
        let calls = std::fs::read_to_string(log).unwrap();
        assert_eq!(
            calls,
            "argv:--autostart=false send -s session:s -b block:b\nstdin:/effort high\nargv:--autostart=false send-key -s session:s -b block:b enter\nstdin:\n"
        );
    }

    /// A stand-in `rex` whose body is a shell `case` on its argv; every call
    /// is logged first.
    fn scripted_rex(test: &str, cases: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ops-fake-rex-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("calls.log");
        let script = dir.join("rex");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf 'argv:%s\\n' \"$*\" >> '{log}'\ncase \"$*\" in\n{cases}\nesac\n",
                log = log.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (script, log)
    }

    fn argv(log: &PathBuf) -> Vec<String> {
        std::fs::read_to_string(log)
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("argv:"))
            .map(str::to_string)
            .collect()
    }

    /// `rex client ls --json` on a server with this machine's Rex.app
    /// (unix), another machine's attached over the tailnet, and a CLI call.
    const TWO_APPS: &str = r#"{"clients":[
        {"client_id":"client:mini","info":{"kind":"app","label":"Mini"},"principal":{"kind":"tailscale","transport":"tailscale","node":"mini"},"connection_state":"connected"},
        {"client_id":"client:cli","info":{"kind":"cli"},"principal":{"kind":"peer","transport":"unix"},"connection_state":"connected"},
        {"client_id":"client:studio","info":{"kind":"app","label":"Studio"},"principal":{"kind":"peer","transport":"unix"},"connection_state":"connected"}
    ]}"#;

    #[tokio::test]
    async fn keys_and_focus_use_rex_syntax_and_never_autostart() {
        let (script, log) = scripted_rex(
            "keys",
            &format!("*client\\ ls*) printf '%s' '{TWO_APPS}';;"),
        );
        let cli = RexCli::new(script);
        cli.send_keys("session:s", "block:b", &["esc".into(), "ctrl+c".into()])
            .await
            .unwrap();
        cli.focus("session:s", Some("window:w"), Some("block:b"))
            .await
            .unwrap();
        assert_eq!(
            argv(&log),
            [
                "argv:--autostart=false send-key -s session:s -b block:b escape ctrl+c",
                "argv:--autostart=false client ls --json",
                "argv:--autostart=false do -C client:studio session.select session_id=session:s window_id=window:w",
                "argv:--autostart=false focus -s session:s block:b",
            ]
        );
    }

    #[test]
    fn only_one_connected_unix_app_client_is_this_machines_rex_app() {
        let pick = |s: &str| local_app_client(&serde_json::from_str(s).unwrap());
        assert_eq!(pick(TWO_APPS).as_deref(), Some("client:studio"));
        // Only another machine's Rex.app: never select on its screen.
        assert_eq!(
            pick(
                r#"{"clients":[{"client_id":"client:mini","info":{"kind":"app"},"principal":{"transport":"tailscale"},"connection_state":"connected"}]}"#
            ),
            None
        );
        // Two local apps are as ambiguous to Ops as to Rex.
        assert_eq!(
            pick(
                r#"{"clients":[
                {"client_id":"client:a","info":{"kind":"app"},"principal":{"transport":"unix"},"connection_state":"connected"},
                {"client_id":"client:b","info":{"kind":"app"},"principal":{"transport":"unix"},"connection_state":"connected"}]}"#
            ),
            None
        );
        assert_eq!(pick(r#"{"clients":[]}"#), None);
    }

    #[tokio::test]
    async fn with_no_local_rex_app_a_focus_skips_the_select() {
        let (script, log) = scripted_rex(
            "no-local-app",
            r#"*client\ ls*) printf '%s' '{"clients":[{"client_id":"client:mini","info":{"kind":"app"},"principal":{"transport":"tailscale"},"connection_state":"connected"}]}';;"#,
        );
        let cli = RexCli::new(script);
        cli.focus("session:s", Some("window:w"), Some("block:b"))
            .await
            .unwrap();
        assert_eq!(
            argv(&log),
            [
                "argv:--autostart=false client ls --json",
                "argv:--autostart=false focus -s session:s block:b",
            ]
        );
        let err = cli.focus("session:s", None, None).await.unwrap_err();
        assert!(format!("{err:#}").contains("open Rex"), "{err:#}");
    }

    #[tokio::test]
    async fn a_session_closed_mid_read_is_gone_not_a_failure() {
        let (script, _) = scripted_rex(
            "vanished",
            "*session:gone*) echo 'Error: session target \"session:gone\" not found' >&2; exit 3;;\n*) echo 'Error: server exploded' >&2; exit 1;;",
        );
        let cli = RexCli::new(script);
        assert!(cli.snapshot("session:gone").await.unwrap().is_none());
        let err = cli.snapshot("session:here").await.unwrap_err();
        assert!(format!("{err:#}").contains("server exploded"), "{err:#}");
    }

    #[tokio::test]
    async fn version_and_sessions_read_the_json_rex_prints() {
        let (cli, _) = fake_rex(
            "version",
            r#"{"rex_version":"0.1.0","sessions":[{"session_id":"session:a","label":"Tempus"}]}"#,
        );
        assert_eq!(cli.version().await.unwrap(), "0.1.0");
        assert_eq!(
            cli.sessions().await.unwrap(),
            vec![("session:a".to_string(), "Tempus".to_string())]
        );
        let (bad, _) = fake_rex("garbage", "not json");
        assert!(format!("{:#}", bad.version().await.unwrap_err()).contains("non-JSON"));
    }

    #[tokio::test]
    async fn a_remote_server_rides_on_every_call_and_still_never_autostarts() {
        let (cli, log) = fake_rex("remote", r#"{"rex_version":"0.1.0"}"#);
        let cli = cli.with_server(Some("https://studio-rex.example.ts.net".into()));
        assert!(cli.is_remote());
        cli.version().await.unwrap();
        cli.prompt("session:s", "block:b", "hi").await.unwrap();
        let mut events = cli.events().unwrap();
        events.wait().await.unwrap();
        let calls = std::fs::read_to_string(log).unwrap();
        let argv: Vec<&str> = calls.lines().filter(|l| l.starts_with("argv:")).collect();
        assert_eq!(
            argv,
            [
                "argv:--autostart=false -S https://studio-rex.example.ts.net api call server.version",
                "argv:--autostart=false -S https://studio-rex.example.ts.net send -s session:s -b block:b",
                "argv:--autostart=false -S https://studio-rex.example.ts.net send-key -s session:s -b block:b enter",
                "argv:--autostart=false -S https://studio-rex.example.ts.net events --all --json",
            ]
        );
        assert!(calls.contains("stdin:hi"), "{calls}");
    }

    #[tokio::test]
    async fn a_failing_remote_call_names_the_remote_check() {
        let dir =
            std::env::temp_dir().join(format!("ops-fake-rex-{}-remote-fail", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("rex");
        std::fs::write(
            &script,
            "#!/bin/sh\necho 'cannot reach server' >&2\nexit 1\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cli = RexCli::new(script).with_server(Some("studio".into()));
        let text = format!("{:#}", cli.version().await.unwrap_err());
        assert!(text.contains("cannot reach server"), "{text}");
        assert!(text.contains("rex -S studio whoami"), "{text}");
    }

    #[tokio::test]
    async fn a_failed_select_still_focuses_the_block_but_fails_without_one() {
        let (script, log) = scripted_rex(
            "select",
            &format!("*client\\ ls*) printf '%s' '{TWO_APPS}';;\n*session.select*) echo 'more than one app client' >&2; exit 1;;"),
        );
        let remote = RexCli::new(script.clone()).with_server(Some("studio".into()));
        remote
            .focus("session:s", Some("window:w"), Some("block:b"))
            .await
            .unwrap();
        let local = RexCli::new(script);
        local
            .focus("session:s", Some("window:w"), Some("block:b"))
            .await
            .unwrap();
        assert_eq!(
            argv(&log),
            [
                "argv:--autostart=false -S studio do session.select session_id=session:s window_id=window:w",
                "argv:--autostart=false -S studio focus -s session:s block:b",
                "argv:--autostart=false client ls --json",
                "argv:--autostart=false do -C client:studio session.select session_id=session:s window_id=window:w",
                "argv:--autostart=false focus -s session:s block:b",
            ]
        );
        let err = local.focus("session:s", None, None).await.unwrap_err();
        assert!(
            format!("{err:#}").contains("more than one app client"),
            "{err:#}"
        );
    }
}
