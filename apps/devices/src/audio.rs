//! Volume slider and output list, on top of `pactl` and `scripts/audio-output`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, Cast, WidgetExt};
use gtk::{gio, glib};
use serde_json::Value;

use crate::coalesce::Coalesce;
use crate::level::{Level, SPEAKER};
use crate::pactl::{self, run, text};
use kit::ui;

#[derive(Clone, PartialEq)]
struct Output {
    label: String,
    /// Arguments for `audio-output` that select this entry.
    select: Vec<String>,
    current: bool,
}

struct Sink {
    level: (u32, bool),
    port: String,
    card: String,
}

pub struct Audio {
    pub root: gtk::Box,
    level: Rc<Level>,
    outputs: gtk::Box,
    shown: RefCell<Option<Vec<Output>>>,
    updates: Rc<Coalesce>,
    events: RefCell<Option<gio::Subprocess>>,
}

impl Audio {
    pub fn new() -> Rc<Self> {
        let level = Level::new("Volume", SPEAKER, "sink", "@DEFAULT_SINK@");
        let outputs = ui::vbox(2);

        let root = ui::card(&[
            level.root.upcast_ref(),
            ui::label("Output", &["dim"]).upcast_ref(),
            outputs.upcast_ref(),
        ]);

        let audio = Rc::new(Self {
            root,
            level,
            outputs,
            shown: RefCell::default(),
            updates: Rc::default(),
            events: RefCell::default(),
        });
        let weak = Rc::downgrade(&audio);
        let reload = move || {
            if let Some(audio) = weak.upgrade() {
                audio.reload();
            }
        };
        audio.level.connect_sent(reload.clone());
        audio
            .events
            .replace(pactl::subscribe(&["sink", "card", "server"], reload));
        audio.reload();
        audio
    }

    pub fn focus(&self) {
        self.level.focus();
    }

    pub fn stop(&self) {
        if let Some(events) = self.events.take() {
            events.force_exit();
        }
    }

    /// Reads the audio state again.
    fn reload(self: &Rc<Self>) {
        let audio = self.clone();
        self.updates.trigger(async move || {
            let sinks = run(&["pactl", "-f", "json", "list", "sinks"]).await;
            let default = run(&["pactl", "get-default-sink"]).await;
            let rows = run(&[&audio_output(), "rows"]).await;
            let default = default.unwrap_or_default();
            audio.show(
                parse_sink(&sinks.unwrap_or_default(), default.trim()),
                default.trim(),
                &rows.unwrap_or_default(),
            );
        });
    }

    fn show(self: &Rc<Self>, sink: Option<Sink>, default: &str, rows: &str) {
        self.level.show(sink.as_ref().map(|sink| sink.level));
        let outputs = parse_outputs(rows, sink.as_ref(), default);
        if self.shown.borrow().as_ref() == Some(&outputs) {
            return;
        }
        ui::clear(&self.outputs);
        if outputs.is_empty() {
            self.outputs
                .append(&ui::label("No outputs available", &["dim"]));
        }
        for output in &outputs {
            self.outputs.append(&self.output_row(output));
        }
        self.shown.replace(Some(outputs));
    }

    fn output_row(self: &Rc<Self>, output: &Output) -> gtk::Button {
        let button = ui::choice_row(&output.label, output.current);
        if !output.current {
            let (audio, select) = (self.clone(), output.select.clone());
            button.connect_clicked(move |_| {
                let (audio, select) = (audio.clone(), select.clone());
                glib::spawn_future_local(async move {
                    audio.outputs.set_sensitive(false);
                    let script = audio_output();
                    let mut command = vec![script.as_str()];
                    command.extend(select.iter().map(String::as_str));
                    run(&command).await;
                    audio.outputs.set_sensitive(true);
                    audio.reload();
                });
            });
        }
        button
    }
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
mod tests {
    use super::{parse_outputs, parse_sink};

    const SINKS: &str = r#"[{"name":"hdmi","mute":true,"active_port":"p1",
        "volume":{"front-left":{"value_percent":"40%"},"front-right":{"value_percent":"60%"}},
        "properties":{"device.name":"card0"}}]"#;

    #[test]
    fn reads_the_default_sink() {
        let sink = parse_sink(SINKS, "hdmi").unwrap();
        assert_eq!(sink.level, (60, true));
        assert!(parse_sink(SINKS, "other").is_none());
        assert!(parse_sink("", "hdmi").is_none());
    }

    #[test]
    fn marks_the_current_output() {
        let rows = "LG\tcard\tcard0\toutput:x\tp1\nLine\tcard\tcard0\toutput:y\tp2\nJBL\tsink\tbluez\t\t\nbad";
        let sink = parse_sink(SINKS, "hdmi");
        let outputs = parse_outputs(rows, sink.as_ref(), "hdmi");
        let current: Vec<bool> = outputs.iter().map(|o| o.current).collect();
        assert_eq!(current, [true, false, false]);
        assert_eq!(outputs[1].select, ["select-card", "card0", "p2"]);
        assert_eq!(outputs[2].select, ["select-sink", "bluez"]);
        assert!(parse_outputs(rows, None, "bluez")[2].current);
    }
}
