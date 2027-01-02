//! Processes, and the apps that they belong to.

use std::path::PathBuf;

/// A process; the start time tells it from a later one with the same number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Id {
    pub pid: i32,
    pub start: u64,
}

#[derive(Clone, Debug)]
pub struct Process {
    pub id: Id,
    pub parent: i32,
    /// A thread of the kernel, not a program.
    pub kernel: bool,
    pub name: String,
    pub command: String,
    /// Empty when it belongs to someone else.
    pub program: PathBuf,
    pub uid: u32,
    pub user: String,
    pub state: char,
    pub threads: u32,
    /// Share of the whole machine in percent.
    pub cpu: f64,
    /// Bytes of its own, without what it shares with others.
    pub memory: u64,
    /// Bytes per second, unknown for processes of others.
    pub disk: Option<f64>,
    /// Percent of the graphics processor, where it can be read.
    pub gpu: Option<f64>,
}

/// An installed app, from its desktop file.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Without ".desktop".
    pub id: String,
    pub name: String,
    /// The file name of its program.
    pub program: String,
    pub icon: Option<String>,
}

#[derive(Debug)]
pub struct App {
    /// Stays the same while the app runs.
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
    pub has_window: bool,
    /// Ending these ends the app.
    pub roots: Vec<Id>,
    /// Indexes of all its processes.
    pub members: Vec<usize>,
}
