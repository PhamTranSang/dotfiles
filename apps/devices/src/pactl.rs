//! Runs `pactl` and other commands, and reads their output.

use std::ffi::OsStr;

use gtk::prelude::DataInputStreamExtManual;
use gtk::{gio, glib};
use serde_json::Value;

pub fn spawn(command: &[&str]) -> Option<gio::Subprocess> {
    let launcher = gio::SubprocessLauncher::new(
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE,
    );
    launcher.setenv("LC_ALL", "C.UTF-8", true);
    let command: Vec<&OsStr> = command.iter().map(OsStr::new).collect();
    launcher
        .spawn(&command)
        .inspect_err(|error| eprintln!("devices: {error}"))
        .ok()
}

/// Runs a command and returns its output if it succeeded.
pub fn run(command: &[&str]) -> impl Future<Output = Option<String>> + 'static {
    let process = spawn(command);
    async move {
        let process = process?;
        let (stdout, _) = process.communicate_utf8_future(None).await.ok()?;
        process
            .is_successful()
            .then(|| stdout.map(String::from).unwrap_or_default())
    }
}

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
pub fn level(object: &Value) -> Option<(u32, bool)> {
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
