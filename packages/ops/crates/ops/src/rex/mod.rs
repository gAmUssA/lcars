//! Rex (superlogical's terminal multiplexer) as an agent source: programs
//! report what they are doing with OSC 7501 program status, and the `rex`
//! CLI streams those reports. See ADR 0004 and `docs/rex-api.md`.

pub mod cli;
pub mod client;
pub mod state;
