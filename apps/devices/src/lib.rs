//! Sound, network and Bluetooth: what they report, and the cards that show and
//! change it. For the quick panel and the settings.

mod audio;
mod bluetooth;
pub mod bluez;
pub mod bus;
mod coalesce;
mod editor;
mod level;
mod network;
mod nm;
mod pactl;
mod picker;
mod sound;

pub use audio::Audio;
pub use bluetooth::Bluetooth;
pub use coalesce::Coalesce;
pub use network::NetworkCards;
pub use pactl::run;
pub use picker::{Choice, Picker};
pub use sound::Sound;

/// For the cards, to load with the style of the app.
pub const STYLE: &str = include_str!("style.css");
