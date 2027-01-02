//! What sway starts at login.

/// A command in the config.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Start {
    pub command: String,
    /// The file name of its program.
    pub program: String,
    /// Such as "config:30".
    pub source: String,
    /// Also runs again when the config is loaded again.
    pub always: bool,
}
