//! A service of systemd, and what can be done with it.

use super::row::Section;

/// Two of them can have the same name, one in each section.
pub type Key = (Section, String);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Start,
    Stop,
    Restart,
}

impl Action {
    /// As in "Stopping docker".
    pub fn doing(self) -> &'static str {
        match self {
            Action::Start => "Starting",
            Action::Stop => "Stopping",
            Action::Restart => "Restarting",
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub enum Outcome {
    /// With a remark of systemd, if any.
    Done(Option<String>),
    NeedsPassword,
    WrongPassword,
    Failed(String),
}
