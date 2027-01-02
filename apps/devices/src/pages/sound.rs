//! Sound page: output, microphone, the volume of each app, and device modes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, Cast, WidgetExt};
use gtk::{gio, glib};
use kit_ui::{self as ui, Choice, Dropdown};

use crate::models::sound::{Card, Input, Item, State, Stream};
use crate::pages::audio::Audio;
use crate::pages::{MICROPHONE, SPEAKER, volume};
use crate::services::coalesce::Coalesce;
use crate::services::{pactl, sound};

struct StreamRow {
    root: gtk::Box,
    detail: gtk::Label,
    level: Rc<ui::Level>,
    device: Rc<Dropdown>,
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
    profile: Rc<Dropdown>,
}

pub struct Sound {
    pub root: gtk::Box,
    output: Rc<Audio>,
    microphone: Rc<ui::Level>,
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
        let microphone = volume(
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
        sound
            .events
            .replace(pactl::subscribe(sound::EVENTS, reload));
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
            sound.show(&sound::read().await);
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
                let profile = Dropdown::new(&card.label, move |profile| {
                    sound::set_profile(&name, profile);
                });
                let root = ui::vbox(6);
                root.append(&ui::wide_label(&card.label, &[]));
                root.append(&profile.root);
                self.cards.append(&root);
                CardRow { root, profile }
            });
            row.profile.show(&choices(&card.profiles), &card.active);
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
    fn show(&self, streams: &[Stream], devices: &[Item], reload: &(impl Fn() + Clone + 'static)) {
        let choices = choices(devices);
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
            row.device.show(&choices, &stream.device);
            row.device.root.set_visible(devices.len() > 1);
        }
        self.empty.set_visible(streams.is_empty());
        self.list.set_visible(!streams.is_empty());
    }

    fn row(&self, stream: &Stream) -> StreamRow {
        let index = stream.index.to_string();
        let name = ui::label(&stream.app, &["title"]);
        let detail = ui::wide_label("", &["dim"]);
        let level = volume(
            &format!("{} volume", stream.app),
            self.icons,
            self.kind,
            &index,
        );
        let kind = self.kind;
        let device = Dropdown::new(&format!("{} device", stream.app), move |device| {
            sound::move_stream(kind, &index, device);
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
            glib::spawn_future_local(async move { sound::use_input(&input).await });
        });
    }
    button
}

fn choices(items: &[Item]) -> Vec<Choice> {
    let choices = items.iter().map(|item| Choice {
        id: item.id.clone(),
        label: item.label.clone(),
    });
    choices.collect()
}
