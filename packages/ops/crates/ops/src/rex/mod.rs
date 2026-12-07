//! Rex (superlogical's terminal multiplexer) as an agent source: programs
//! report what they are doing with OSC 7501 program status, and the `rex`
//! CLI streams those reports. See ADR 0004 and `docs/rex-api.md`.

pub mod cli;
pub mod client;
pub mod state;

/// Install a stand-in `rex` shell script for tests. Tests run in parallel
/// threads, and a thread that forks while this one still has the script
/// open for writing leaves the file "busy" until its child execs, so a run
/// can fail with ETXTBSY (os error 26) on Linux. The script is probed until
/// it executes; a probe exits before the body runs and logs nothing.
#[cfg(test)]
pub(crate) fn install_fake_script(path: &std::path::Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let body = body.strip_prefix("#!/bin/sh\n").unwrap_or(body);
    std::fs::write(
        path,
        format!("#!/bin/sh\n[ -n \"$OPS_FAKE_PROBE\" ] && exit 0\n{body}"),
    )
    .unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    const ETXTBSY: i32 = 26;
    const ATTEMPTS: usize = 100;
    for _ in 0..ATTEMPTS {
        match std::process::Command::new(path)
            .env("OPS_FAKE_PROBE", "1")
            .status()
        {
            Err(err) if err.raw_os_error() == Some(ETXTBSY) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Ok(status) if status.success() => return,
            other => panic!("fake rex at {} does not run: {other:?}", path.display()),
        }
    }
    panic!("fake rex at {} stayed busy", path.display());
}
