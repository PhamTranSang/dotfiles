//! The settings of keyboards, mice and touchpads.

use desktop::sway;
use serde_json::Value;

use crate::services::store;

/// All of them, as sway describes them.
pub struct Devices(Value);

pub fn read() -> Devices {
    Devices(sway::inputs())
}

impl Devices {
    pub fn has(&self, kind: &str) -> bool {
        self.of(kind).next().is_some()
    }

    /// The first value that a device of this kind has. For a switch, 1 is on.
    pub fn value(&self, kind: &str, setting: &str) -> Option<f64> {
        self.of(kind).find_map(|device| value(device, setting))
    }

    /// A mouse often counts as two devices, and one of them has no speed.
    fn of(&self, kind: &str) -> impl Iterator<Item = &Value> {
        let devices = self.0.as_array().into_iter().flatten();
        devices.filter(move |device| {
            // A power button is a keyboard, too; all have the same values.
            device["type"] == kind && (kind == "keyboard" || device["libinput"].is_object())
        })
    }
}

fn value(device: &Value, setting: &str) -> Option<f64> {
    match setting {
        "repeat_delay" | "repeat_rate" => device[setting].as_f64(),
        "pointer_accel" => device["libinput"]["accel_speed"].as_f64(),
        _ => {
            let word = device["libinput"][setting].as_str()?;
            Some(f64::from(word == words(setting)[1]))
        }
    }
}

/// Of a switch, for off and on.
fn words(setting: &str) -> [&'static str; 2] {
    match setting {
        "accel_profile" => ["flat", "adaptive"],
        _ => ["disabled", "enabled"],
    }
}

pub fn switch(device: &str, setting: &str, on: bool) -> Result<(), String> {
    set(device, setting, words(setting)[usize::from(on)])
}

pub fn set(device: &str, setting: &str, value: &str) -> Result<(), String> {
    let key = format!("input type:{device} {setting}");
    sway::run(&format!("{key} {value}")).and_then(|()| store::set(&key, Some(value)))
}

#[cfg(test)]
mod tests;
