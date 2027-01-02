//! What all sound needs from `pactl`.

use gtk::prelude::DataInputStreamExtManual;
use gtk::{gio, glib};
use serde_json::Value;

use crate::models::sound::Volume;
use crate::services::command::{run, spawn};

/// Calls `on_change` when one of `kinds` changes, such as "sink" or "card".
/// The returned process has to be stopped by the caller.
pub fn subscribe(
    kinds: &'static [&'static str],
    on_change: impl Fn() + 'static,
) -> Option<gio::Subprocess> {
    let process = spawn(&["pactl", "subscribe"])?;
    let stdout = process.stdout_pipe()?;
    glib::spawn_future_local(async move {
        let lines = gio::DataInputStream::new(&stdout);
        while let Ok(Some(line)) = lines.read_line_utf8_future(glib::Priority::DEFAULT).await {
            // Our own pactl calls cause "client" events, so the kind matters.
            if line.split_whitespace().any(|word| kinds.contains(&word)) {
                on_change();
            }
        }
    });
    Some(process)
}

/// Volume in percent (the loudest channel) and whether it is muted.
pub fn level(object: &Value) -> Option<Volume> {
    let volume = object["volume"]
        .as_object()?
        .values()
        .filter_map(|channel| {
            let percent = channel["value_percent"].as_str()?;
            percent.trim_end_matches('%').parse().ok()
        })
        .max()?;
    Some((volume, object["mute"] == true))
}

pub fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// `kind` is such as "sink", and `target` its name or number.
pub fn toggle_mute(kind: &str, target: &str) {
    let command = format!("set-{kind}-mute");
    glib::spawn_future_local(run(&["pactl", &command, target, "toggle"]));
}

pub async fn set_volume(kind: &str, target: &str, percent: u32) {
    let command = format!("set-{kind}-volume");
    run(&["pactl", &command, target, &format!("{percent}%")]).await;
}
