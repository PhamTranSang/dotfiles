//! What happens after some time without use.
//! `scripts/idle` reads the same lines and starts swayidle.

use devices::run;
use gtk::glib;

use crate::services::store;

pub struct Timer {
    key: &'static str,
    /// The seconds without a line in the settings.
    normal: u32,
}

pub const LOCK: Timer = Timer {
    key: "set $lock_after",
    normal: 300,
};
pub const SCREEN_OFF: Timer = Timer {
    key: "set $screen_off_after",
    normal: 0,
};
pub const SLEEP: Timer = Timer {
    key: "set $sleep_after",
    normal: 0,
};

impl Timer {
    /// 0 is never.
    pub fn seconds(&self) -> u32 {
        let seconds = store::get(self.key).and_then(|value| value.parse().ok());
        seconds.unwrap_or(self.normal)
    }

    pub fn set(&self, seconds: &str) -> Result<(), String> {
        store::set(self.key, Some(seconds))?;
        let script = store::directory().join("scripts/idle");
        let script = script.to_string_lossy().into_owned();
        glib::spawn_future_local(async move { run(&[&script]).await });
        Ok(())
    }
}
