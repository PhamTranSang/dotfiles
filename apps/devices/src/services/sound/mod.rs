//! Microphones, device modes, and the apps that play or record.

use gtk::glib;
use serde_json::Value;

use crate::models::sound::{Card, Input, Item, State, Stream};
use crate::services::command::run;
use crate::services::pactl::{self, text};

/// What changes something here.
pub const EVENTS: &[&str] = &[
    "sink",
    "source",
    "sink-input",
    "source-output",
    "card",
    "server",
];

pub async fn read() -> State {
    let list = run(&["pactl", "-f", "json", "list"]).await;
    let source = run(&["pactl", "get-default-source"]).await;
    let state = parse(&list.unwrap_or_default(), source.unwrap_or_default().trim());
    state.unwrap_or_default()
}

pub async fn use_input(input: &Input) {
    if let Some(port) = &input.port {
        run(&["pactl", "set-source-port", &input.source, port]).await;
    }
    run(&["pactl", "set-default-source", &input.source]).await;
}

pub fn set_profile(card: &str, profile: &str) {
    glib::spawn_future_local(run(&["pactl", "set-card-profile", card, profile]));
}

/// Lets an app play on or record from another device. `kind` is "sink-input" or
/// "source-output".
pub fn move_stream(kind: &str, index: &str, device: &str) {
    let command = format!("move-{kind}");
    glib::spawn_future_local(run(&["pactl", &command, index, device]));
}

/// Reads `pactl -f json list`.
fn parse(json: &str, default_source: &str) -> Option<State> {
    let all: Value = serde_json::from_str(json).ok()?;
    let list = |kind: &str| all[kind].as_array().cloned().unwrap_or_default();
    let devices = |objects: &[Value]| {
        objects
            .iter()
            .map(|object| Item {
                id: object["index"].to_string(),
                label: device_label(object),
            })
            .collect()
    };
    let sinks = list("sinks");
    let mut sources = list("sources");
    // A monitor records what a speaker plays; it is not a microphone.
    sources.retain(|source| source["properties"]["device.class"] != "monitor");

    let mut playing = list("sink_inputs");
    // The sound server says "corked" for paused.
    playing.retain(|stream| stream["corked"] != true);

    let mut cards: Vec<Card> = list("cards").iter().filter_map(parse_card).collect();
    cards.sort_by(|a, b| a.label.cmp(&b.label));
    Some(State {
        microphone: sources
            .iter()
            .find(|source| source["name"] == default_source)
            .and_then(pactl::level),
        inputs: sources
            .iter()
            .flat_map(|source| parse_inputs(source, default_source))
            .collect(),
        playing: parse_streams(&playing, "sink"),
        recording: parse_streams(&list("source_outputs"), "source"),
        sinks: devices(&sinks),
        sources: devices(&sources),
        cards,
    })
}

fn device_label(device: &Value) -> String {
    let label = text(&device["description"]);
    if label.is_empty() {
        text(&device["name"])
    } else {
        label
    }
}

fn parse_inputs(source: &Value, default: &str) -> Vec<Input> {
    let name = text(&source["name"]);
    let is_default = name == default;
    let ports: Vec<&Value> = source["ports"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|port| port["availability"] != "not available")
        .collect();
    if ports.is_empty() {
        return vec![Input {
            label: device_label(source),
            source: name,
            port: None,
            current: is_default,
        }];
    }
    let device = text(&source["properties"]["device.description"]);
    ports
        .into_iter()
        .map(|port| Input {
            label: match text(&port["description"]) {
                port if device.is_empty() => port,
                port => format!("{port} — {device}"),
            },
            source: name.clone(),
            port: Some(text(&port["name"])),
            current: is_default && port["name"] == source["active_port"],
        })
        .collect()
}

fn parse_streams(streams: &[Value], device: &str) -> Vec<Stream> {
    streams
        .iter()
        .filter_map(|stream| {
            let properties = &stream["properties"];
            // Level meters of pavucontrol are not recordings.
            if properties["application.id"] == "org.PulseAudio.pavucontrol" {
                return None;
            }
            let media = text(&properties["media.name"]);
            let app = [
                "application.name",
                "application.process.binary",
                "node.name",
            ]
            .iter()
            .map(|key| text(&properties[*key]))
            .find(|name| !name.is_empty())
            .unwrap_or_else(|| "Unknown app".to_owned());
            Some(Stream {
                index: stream["index"].as_u64()?,
                // Firefox calls a stream without a name "(null)".
                detail: if media == app || media == "(null)" {
                    String::new()
                } else {
                    media
                },
                app,
                level: pactl::level(stream),
                device: stream[device].to_string(),
            })
        })
        .collect()
}

fn parse_card(card: &Value) -> Option<Card> {
    let active = text(&card["active_profile"]);
    let mut profiles: Vec<(&String, &Value)> = card["profiles"]
        .as_object()?
        .iter()
        .filter(|(name, profile)| profile["available"] != false || **name == active)
        .collect();
    profiles.sort_by_key(|(_, profile)| std::cmp::Reverse(profile["priority"].as_i64()));
    let name = text(&card["name"]);
    let label = text(&card["properties"]["device.description"]);
    Some(Card {
        label: if label.is_empty() {
            name.clone()
        } else {
            label
        },
        name,
        profiles: profiles
            .into_iter()
            .map(|(name, profile)| Item {
                id: name.clone(),
                label: text(&profile["description"]),
            })
            .collect(),
        active,
    })
}

#[cfg(test)]
mod tests;
