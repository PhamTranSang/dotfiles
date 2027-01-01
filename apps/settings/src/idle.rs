//! Lock & sleep page: what happens while nobody uses the computer.
//! `scripts/idle` reads the same lines and starts swayidle.

use std::rc::Rc;

use devices::{Choice, Picker, run};
use gtk::glib;
use gtk::prelude::{BoxExt, WidgetExt};
use kit::ui;

use crate::{Notice, store};

/// Key, name, description, and the seconds without a line in the settings.
const TIMES: [(&str, &str, &str, u32); 3] = [
    (
        "set $lock_after",
        "Lock the screen",
        "Waits while sound is playing or a window is fullscreen",
        300,
    ),
    (
        "set $screen_off_after",
        "Turn off the monitors",
        "Any key or the mouse turns them on again",
        0,
    ),
    (
        "set $sleep_after",
        "Suspend",
        "Waits like the lock. The screen is locked when it wakes up",
        0,
    ),
];
const MINUTES: [u32; 9] = [0, 1, 2, 3, 5, 10, 15, 30, 60];

pub struct Idle {
    pub root: gtk::Box,
    pickers: Vec<Rc<Picker>>,
}

impl Idle {
    pub fn new(notice: &Notice) -> Rc<Self> {
        let root = ui::vbox(8);
        root.append(&ui::label("When the computer is not used", &["section"]));
        let card = ui::card(&[]);
        card.set_spacing(14);
        let pickers = TIMES.map(|(key, name, detail, _)| {
            let notice = notice.clone();
            let picker = Picker::new(name, move |seconds| {
                let saved = store::set(key, Some(seconds));
                if saved.is_ok() {
                    let script = store::directory().join("scripts/idle");
                    let script = script.to_string_lossy().into_owned();
                    glib::spawn_future_local(async move { run(&[&script]).await });
                }
                notice.report(saved);
            });
            picker.root.set_hexpand(false);
            picker.root.set_size_request(170, -1);
            card.append(&ui::setting(name, detail, &picker.root));
            picker
        });
        root.append(&card);
        Rc::new(Idle {
            root,
            pickers: pickers.into(),
        })
    }

    pub fn reload(&self) {
        for (picker, (key, _, _, normal)) in self.pickers.iter().zip(TIMES) {
            let seconds = store::get(key).and_then(|value| value.parse().ok());
            let seconds: u32 = seconds.unwrap_or(normal);
            let mut choices: Vec<u32> = MINUTES.iter().map(|minutes| minutes * 60).collect();
            if !choices.contains(&seconds) {
                choices.push(seconds);
            }
            let choices: Vec<Choice> = choices
                .into_iter()
                .map(|seconds| Choice {
                    id: seconds.to_string(),
                    label: name(seconds),
                })
                .collect();
            picker.show(&choices, &seconds.to_string());
        }
    }
}

fn name(seconds: u32) -> String {
    match seconds {
        0 => "Never".into(),
        60 => "After 1 minute".into(),
        3600 => "After 1 hour".into(),
        seconds if seconds % 60 == 0 => format!("After {} minutes", seconds / 60),
        seconds => format!("After {seconds} seconds"),
    }
}
