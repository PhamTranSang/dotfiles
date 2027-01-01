//! Sound page: output, microphone, the volume of each app, and device modes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, Cast, WidgetExt};
use gtk::{gio, glib};
use serde_json::Value;

use crate::audio::Audio;
use crate::coalesce::Coalesce;
use crate::level::{Level, MICROPHONE, SPEAKER};
use crate::pactl::{self, run, text};
use crate::picker::{Choice, Picker};
use kit::ui;

const EVENTS: &[&str] = &[
    "sink",
    "source",
    "sink-input",
    "source-output",
    "card",
    "server",
];

/// A microphone, or one of the sockets of a sound card.
#[derive(Clone, Debug, PartialEq)]
struct Input {
    label: String,
    source: String,
    port: Option<String>,
    current: bool,
}

/// An app that plays or records.
#[derive(Debug, PartialEq)]
struct Stream {
    index: u64,
    app: String,
    detail: String,
    level: Option<(u32, bool)>,
    device: String,
}

#[derive(Debug, PartialEq)]
struct Card {
    name: String,
    label: String,
    profiles: Vec<Choice>,
    active: String,
}

#[derive(Debug, Default, PartialEq)]
struct State {
    microphone: Option<(u32, bool)>,
    inputs: Vec<Input>,
    playing: Vec<Stream>,
    recording: Vec<Stream>,
    sinks: Vec<Choice>,
    sources: Vec<Choice>,
    cards: Vec<Card>,
}

struct StreamRow {
    root: gtk::Box,
    detail: gtk::Label,
    level: Rc<Level>,
    device: Rc<Picker>,
}

/// The apps that play, or the apps that record.
struct Streams {
    root: gtk::Box,
    list: gtk::Box,
    empty: gtk::Label,
    rows: RefCell<HashMap<u64, StreamRow>>,
    kind: &'static str,
    icons: [&'static str; 2],
}

struct CardRow {
    root: gtk::Box,
    profile: Rc<Picker>,
}

pub struct Sound {
    pub root: gtk::Box,
    output: Rc<Audio>,
    microphone: Rc<Level>,
    inputs: gtk::Box,
    shown_inputs: RefCell<Option<Vec<Input>>>,
    playing: Streams,
    recording: Streams,
    cards: gtk::Box,
    card_rows: RefCell<HashMap<String, CardRow>>,
    updates: Rc<Coalesce>,
    events: RefCell<Option<gio::Subprocess>>,
}

impl Sound {
    pub fn new() -> Rc<Self> {
        let output = Audio::new();
        let microphone = Level::new(
            "Microphone volume",
            MICROPHONE,
            "source",
            "@DEFAULT_SOURCE@",
        );
        let inputs = ui::vbox(2);
        let input = ui::card(&[
            microphone.root.upcast_ref(),
            ui::label("Input", &["dim"]).upcast_ref(),
            inputs.upcast_ref(),
        ]);
        let playing = Streams::new("sink-input", SPEAKER, "No app is playing sound");
        let recording = Streams::new(
            "source-output",
            MICROPHONE,
            "No app is using the microphone",
        );
        let cards = ui::vbox(12);
        let devices = ui::card(&[cards.upcast_ref()]);

        let root = ui::vbox(8);
        for (title, section) in [
            ("Speakers", &output.root),
            ("Microphone", &input),
            ("Apps playing", &playing.root),
            ("Apps recording", &recording.root),
            ("Device modes", &devices),
        ] {
            root.append(&ui::label(title, &["section"]));
            root.append(section);
        }

        let sound = Rc::new(Self {
            root,
            output,
            microphone,
            inputs,
            shown_inputs: RefCell::default(),
            playing,
            recording,
            cards,
            card_rows: RefCell::default(),
            updates: Rc::default(),
            events: RefCell::default(),
        });
        let weak = Rc::downgrade(&sound);
        let reload = move || {
            if let Some(sound) = weak.upgrade() {
                sound.reload();
            }
        };
        sound.microphone.connect_sent(reload.clone());
        sound.events.replace(pactl::subscribe(EVENTS, reload));
        sound.reload();
        sound
    }

    pub fn stop(&self) {
        self.output.stop();
        if let Some(events) = self.events.take() {
            events.force_exit();
        }
    }

    fn reload(self: &Rc<Self>) {
        let sound = self.clone();
        self.updates.trigger(async move || {
            let list = run(&["pactl", "-f", "json", "list"]).await;
            let source = run(&["pactl", "get-default-source"]).await;
            let state = parse(&list.unwrap_or_default(), source.unwrap_or_default().trim());
            sound.show(&state.unwrap_or_default());
        });
    }

    fn show(self: &Rc<Self>, state: &State) {
        self.microphone.show(state.microphone);
        if self.shown_inputs.borrow().as_ref() != Some(&state.inputs) {
            ui::clear(&self.inputs);
            if state.inputs.is_empty() {
                self.inputs
                    .append(&ui::label("No microphone available", &["dim"]));
            }
            for input in &state.inputs {
                self.inputs.append(&input_row(input));
            }
            self.shown_inputs.replace(Some(state.inputs.clone()));
        }
        let weak = Rc::downgrade(self);
        let reload = move || {
            if let Some(sound) = weak.upgrade() {
                sound.reload();
            }
        };
        self.playing.show(&state.playing, &state.sinks, &reload);
        self.recording
            .show(&state.recording, &state.sources, &reload);
        self.show_cards(&state.cards);
    }

    fn show_cards(&self, cards: &[Card]) {
        let mut rows = self.card_rows.borrow_mut();
        rows.retain(|name, row| {
            let keep = cards.iter().any(|card| card.name == *name);
            if !keep {
                self.cards.remove(&row.root);
            }
            keep
        });
        for card in cards {
            let row = rows.entry(card.name.clone()).or_insert_with(|| {
                let name = card.name.clone();
                let profile = Picker::new(&card.label, move |profile| {
                    glib::spawn_future_local(run(&["pactl", "set-card-profile", &name, profile]));
                });
                let root = ui::vbox(6);
                root.append(&ui::wide_label(&card.label, &[]));
                root.append(&profile.root);
                self.cards.append(&root);
                CardRow { root, profile }
            });
            row.profile.show(&card.profiles, &card.active);
        }
        if let Some(section) = self.cards.parent() {
            section.set_visible(!cards.is_empty());
            if let Some(title) = section.prev_sibling() {
                title.set_visible(!cards.is_empty());
            }
        }
    }
}

impl Streams {
    fn new(kind: &'static str, icons: [&'static str; 2], empty: &str) -> Self {
        let list = ui::vbox(14);
        let empty = ui::label(empty, &["dim"]);
        Self {
            root: ui::card(&[empty.upcast_ref(), list.upcast_ref()]),
            list,
            empty,
            rows: RefCell::default(),
            kind,
            icons,
        }
    }

    /// Keeps the rows of known streams, so a slider survives other changes.
    fn show(&self, streams: &[Stream], devices: &[Choice], reload: &(impl Fn() + Clone + 'static)) {
        let mut rows = self.rows.borrow_mut();
        rows.retain(|index, row| {
            let keep = streams.iter().any(|stream| stream.index == *index);
            if !keep {
                self.list.remove(&row.root);
            }
            keep
        });
        for stream in streams {
            let row = rows.entry(stream.index).or_insert_with(|| {
                let row = self.row(stream);
                row.level.connect_sent(reload.clone());
                self.list.append(&row.root);
                row
            });
            row.detail.set_text(&stream.detail);
            row.level.show(stream.level);
            row.device.show(devices, &stream.device);
            row.device.root.set_visible(devices.len() > 1);
        }
        self.empty.set_visible(streams.is_empty());
        self.list.set_visible(!streams.is_empty());
    }

    fn row(&self, stream: &Stream) -> StreamRow {
        let index = stream.index.to_string();
        let name = ui::label(&stream.app, &["title"]);
        let detail = ui::wide_label("", &["dim"]);
        let level = Level::new(
            &format!("{} volume", stream.app),
            self.icons,
            self.kind,
            &index,
        );
        let command = format!("move-{}", self.kind);
        let device = Picker::new(&format!("{} device", stream.app), move |device| {
            glib::spawn_future_local(run(&["pactl", &command, &index, device]));
        });
        let root = ui::vbox(6);
        root.append(&ui::hbox(10, &[name.upcast_ref(), detail.upcast_ref()]));
        root.append(&level.root);
        root.append(&device.root);
        StreamRow {
            root,
            detail,
            level,
            device,
        }
    }
}

fn input_row(input: &Input) -> gtk::Button {
    let button = ui::choice_row(&input.label, input.current);
    if !input.current {
        let input = input.clone();
        button.connect_clicked(move |_| {
            let input = input.clone();
            glib::spawn_future_local(async move {
                if let Some(port) = &input.port {
                    run(&["pactl", "set-source-port", &input.source, port]).await;
                }
                run(&["pactl", "set-default-source", &input.source]).await;
            });
        });
    }
    button
}

/// Reads `pactl -f json list`.
fn parse(json: &str, default_source: &str) -> Option<State> {
    let all: Value = serde_json::from_str(json).ok()?;
    let list = |kind: &str| all[kind].as_array().cloned().unwrap_or_default();
    let devices = |objects: &[Value]| {
        objects
            .iter()
            .map(|object| Choice {
                id: object["index"].to_string(),
                label: device_label(object),
            })
            .collect()
    };
    let sinks = list("sinks");
    let mut sources = list("sources");
    // A monitor records what a speaker plays; it is not a microphone.
    sources.retain(|source| source["properties"]["device.class"] != "monitor");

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
        playing: parse_streams(&list("sink_inputs"), "sink"),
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
                detail: if media == app { String::new() } else { media },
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
            .map(|(name, profile)| Choice {
                id: name.clone(),
                label: text(&profile["description"]),
            })
            .collect(),
        active,
    })
}

#[cfg(test)]
mod tests {
    use super::{State, parse};

    const LIST: &str = r#"{
      "sinks":[{"index":1,"name":"hdmi","description":"LG"}],
      "sources":[
        {"index":1,"name":"hdmi.monitor","description":"Monitor","properties":{"device.class":"monitor"}},
        {"index":2,"name":"mic","description":"Built-in","mute":true,"active_port":"rear",
         "volume":{"l":{"value_percent":"30%"}},
         "properties":{"device.class":"sound","device.description":"Card"},
         "ports":[{"name":"front","description":"Front","availability":"not available"},
                  {"name":"rear","description":"Rear","availability":"available"},
                  {"name":"line","description":"Line","availability":"availability unknown"}]},
        {"index":3,"name":"usb","description":"USB mic","properties":{},"ports":[]}],
      "sink_inputs":[{"index":9,"sink":1,"mute":false,"volume":{"l":{"value_percent":"95%"}},
        "properties":{"application.name":"Firefox","media.name":"A video"}}],
      "source_outputs":[
        {"index":5,"source":2,"properties":{"application.id":"org.PulseAudio.pavucontrol"}},
        {"index":6,"source":2,"properties":{"application.process.binary":"obs","media.name":"obs"}}],
      "cards":[{"name":"c","active_profile":"off","properties":{},"profiles":{
        "off":{"description":"Off","priority":0,"available":true},
        "gone":{"description":"Gone","priority":9,"available":false},
        "duplex":{"description":"Duplex","priority":5,"available":true}}}]}"#;

    #[test]
    fn lists_microphones_without_monitors_and_unplugged_sockets() {
        let state = parse(LIST, "mic").unwrap();
        assert_eq!(state.microphone, Some((30, true)));
        let inputs: Vec<_> = state
            .inputs
            .iter()
            .map(|i| (i.label.as_str(), i.current))
            .collect();
        assert_eq!(
            inputs,
            [
                ("Rear — Card", true),
                ("Line — Card", false),
                ("USB mic", false)
            ]
        );
        assert_eq!(state.sources.len(), 2);
    }

    #[test]
    fn lists_apps_and_skips_level_meters() {
        let state = parse(LIST, "mic").unwrap();
        assert_eq!(state.playing[0].app, "Firefox");
        assert_eq!(state.playing[0].detail, "A video");
        assert_eq!(state.playing[0].device, state.sinks[0].id);
        assert_eq!(state.recording.len(), 1);
        assert_eq!(state.recording[0].app, "obs");
        assert_eq!(state.recording[0].detail, "");
    }

    #[test]
    fn lists_usable_device_modes_best_first() {
        let state = parse(LIST, "mic").unwrap();
        let ids: Vec<_> = state.cards[0].profiles.iter().map(|p| &p.id).collect();
        assert_eq!(ids, ["duplex", "off"]);
        assert!(parse("", "mic").is_none());
        assert_eq!(parse("{}", "mic"), Some(State::default()));
    }
}
