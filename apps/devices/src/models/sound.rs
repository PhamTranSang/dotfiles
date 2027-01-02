//! Speakers, microphones, and the apps that use them.

/// Percent, and whether it is muted.
pub type Volume = (u32, bool);

/// One of a list, such as a device or a mode.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub label: String,
}

/// A speaker, or one of the sockets of a sound card.
#[derive(Clone, PartialEq)]
pub struct Output {
    pub label: String,
    /// Arguments for `audio-output` that select this entry.
    pub select: Vec<String>,
    pub current: bool,
}

/// A microphone, or one of the sockets of a sound card.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub label: String,
    pub source: String,
    pub port: Option<String>,
    pub current: bool,
}

/// An app that plays or records.
#[derive(Debug, PartialEq)]
pub struct Stream {
    pub index: u64,
    pub app: String,
    pub detail: String,
    pub level: Option<Volume>,
    pub device: String,
}

#[derive(Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub label: String,
    pub profiles: Vec<Item>,
    pub active: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct State {
    pub microphone: Option<Volume>,
    pub inputs: Vec<Input>,
    pub playing: Vec<Stream>,
    pub recording: Vec<Stream>,
    pub sinks: Vec<Item>,
    pub sources: Vec<Item>,
    pub cards: Vec<Card>,
}
