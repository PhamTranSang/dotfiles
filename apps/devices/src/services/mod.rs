//! Talk to NetworkManager, BlueZ and the sound server. None of them knows a
//! widget.

pub mod bluez;
pub mod bus;
pub mod coalesce;
pub mod command;
pub mod nm;
pub mod output;
pub mod pactl;
pub mod sound;
