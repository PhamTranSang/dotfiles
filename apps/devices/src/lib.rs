//! Sound, network and Bluetooth: what they report, and the pages that show and
//! change it. For the quick panel and the settings.

pub mod models;
mod pages;
mod services;

pub use pages::audio::Audio;
pub use pages::bluetooth::Bluetooth;
pub use pages::network::Network;
pub use pages::sound::Sound;
pub use services::coalesce::Coalesce;
pub use services::command::run;
pub use services::{bluez, bus};
