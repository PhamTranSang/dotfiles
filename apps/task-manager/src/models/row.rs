//! What one line of a table shows: an app, a process, a service or a startup
//! command.

use super::process::Id;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Section {
    App,
    #[default]
    Background,
    /// Services of systemd.
    Session,
    System,
    /// Commands in the config of sway.
    Startup,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::App => "Apps",
            Section::Background => "Background processes",
            Section::Session => "Your session",
            Section::System => "System",
            Section::Startup => "Sway",
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Data {
    pub name: String,
    pub icon: Option<String>,
    pub section: Section,
    pub cpu: f64,
    pub memory: u64,
    pub disk: Option<f64>,
    pub gpu: Option<f64>,
    pub threads: u32,
    /// Only for a process and a service that runs.
    pub pid: Option<i32>,
    pub user: String,
    pub state: &'static str,
    /// For a service its description.
    pub command: String,
    /// When a service or a startup command starts.
    pub starts: &'static str,
    /// Where a startup command stands.
    pub source: String,
    /// What gets the polite signal, and what the hard one.
    pub roots: Vec<Id>,
    pub members: Vec<Id>,
    /// Why it cannot be ended, or a service not be started.
    pub protected: Option<String>,
}
