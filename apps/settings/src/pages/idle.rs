//! Lock & sleep page: what happens while nobody uses the computer.

use std::rc::Rc;

use gtk::prelude::{BoxExt, WidgetExt};
use kit_ui::{self as ui, Choice, Dropdown, Notice};

use crate::services::idle::{LOCK, SCREEN_OFF, SLEEP, Timer};

const TIMES: [(Timer, &str, &str); 3] = [
    (
        LOCK,
        "Lock the screen",
        "Waits while sound is playing or a window is fullscreen",
    ),
    (
        SCREEN_OFF,
        "Turn off the monitors",
        "Any key or the mouse turns them on again",
    ),
    (
        SLEEP,
        "Suspend",
        "Waits like the lock. The screen is locked when it wakes up",
    ),
];
const MINUTES: [u32; 9] = [0, 1, 2, 3, 5, 10, 15, 30, 60];

pub struct Idle {
    pub root: gtk::Box,
    pickers: Vec<Rc<Dropdown>>,
}

impl Idle {
    pub fn new(notice: &Notice) -> Rc<Self> {
        let root = ui::vbox(8);
        root.append(&ui::label("When the computer is not used", &["section"]));
        let card = ui::settings_card(&[]);
        let pickers = TIMES.map(|(timer, name, detail)| {
            let notice = notice.clone();
            let picker = Dropdown::new(name, move |seconds| notice.report(timer.set(seconds)));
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
        for (picker, (timer, ..)) in self.pickers.iter().zip(TIMES) {
            let seconds = timer.seconds();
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
