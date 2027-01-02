//! The speakers, from `pactl` and `scripts/audio-output`.

use gtk::glib;
use serde_json::Value;

use crate::models::sound::{Output, Volume};
use crate::services::command::run;
use crate::services::pactl::{self, text};

/// What changes something here.
pub const EVENTS: &[&str] = &["sink", "card", "server"];

struct Sink {
    level: Volume,
    port: String,
    card: String,
}

/// The volume of the speaker in use, and all that there are.
pub async fn read() -> (Option<Volume>, Vec<Output>) {
    let sinks = run(&["pactl", "-f", "json", "list", "sinks"]).await;
    let default = run(&["pactl", "get-default-sink"]).await;
    let rows = run(&[&audio_output(), "rows"]).await;
    let default = default.unwrap_or_default();
    let sink = parse_sink(&sinks.unwrap_or_default(), default.trim());
    let outputs = parse_outputs(&rows.unwrap_or_default(), sink.as_ref(), default.trim());
    (sink.map(|sink| sink.level), outputs)
}

pub async fn select(output: &Output) {
    let script = audio_output();
    let mut command = vec![script.as_str()];
    command.extend(output.select.iter().map(String::as_str));
    run(&command).await;
}

fn parse_sink(json: &str, default: &str) -> Option<Sink> {
    let sinks: Value = serde_json::from_str(json).ok()?;
    let sink = sinks.as_array()?.iter().find(|s| s["name"] == default)?;
    Some(Sink {
        level: pactl::level(sink)?,
        port: text(&sink["active_port"]),
        card: text(&sink["properties"]["device.name"]),
    })
}

/// Rows are tab-separated: label, kind, card or sink name, profile, port.
fn parse_outputs(rows: &str, sink: Option<&Sink>, default: &str) -> Vec<Output> {
    rows.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [label, kind, target, _profile, port] = fields[..] else {
                return None;
            };
            let (select, current) = if kind == "card" {
                (
                    vec!["select-card", target, port],
                    sink.is_some_and(|s| s.port == port && s.card == target),
                )
            } else {
                (vec!["select-sink", target], target == default)
            };
            Some(Output {
                label: label.to_owned(),
                select: select.into_iter().map(str::to_owned).collect(),
                current,
            })
        })
        .collect()
}

fn audio_output() -> String {
    let path = glib::home_dir().join(".config/sway/scripts/audio-output");
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests;
