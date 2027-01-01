//! Display page: resolution, scale, rotation and place of each monitor.
//!
//! New settings are tried first. Without an answer the old ones come back, in
//! case the monitor shows nothing with them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use devices::{Choice, Picker};
use gtk::glib;
use gtk::prelude::{
    BoxExt, Cast, DeviceExt, DisplayExt, IsA, NativeExt, SeatExt, SurfaceExt, WidgetExt,
};
use kit::shell::Shell;
use kit::{sway, ui};
use serde_json::Value;

use crate::arrange::{self, Map, Place};
use crate::{Notice, store};

const SECONDS: u32 = 15;
const SCALES: [f64; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
const TURNS: [(&str, &str); 4] = [
    ("normal", "Landscape"),
    ("90", "Portrait, turned right"),
    ("180", "Landscape, upside down"),
    ("270", "Portrait, turned left"),
];

/// Width, height and thousandths of a hertz.
type Mode = (i32, i32, i32);

#[derive(Clone, Debug, PartialEq)]
struct Output {
    name: String,
    model: String,
    modes: Vec<Mode>,
    mode: Mode,
    scale: f64,
    turn: String,
    place: Place,
}

/// The lists of one monitor.
struct Card {
    size: Rc<Picker>,
    rate: Rc<Picker>,
    scale: Rc<Picker>,
    turn: Rc<Picker>,
}

pub struct Display {
    pub root: gtk::Box,
    map: Rc<Map>,
    list: gtk::Box,
    cards: RefCell<Vec<Card>>,
    /// As sway has them, and as the page shows them.
    live: RefCell<Vec<Output>>,
    wanted: RefCell<Vec<Output>>,
    /// To go back to, while the question is open.
    old: RefCell<Option<Vec<Output>>>,
    left: Cell<u32>,
    shown: Cell<bool>,
    apply: gtk::Button,
    reset: gtk::Button,
    bar: gtk::Box,
    question: gtk::Label,
    notice: Notice,
}

impl Display {
    pub fn new(shell: &Shell, notice: &Notice) -> Rc<Self> {
        let weak: Rc<RefCell<std::rc::Weak<Self>>> = Rc::default();
        let on = |run: fn(&Rc<Self>)| {
            let weak = weak.clone();
            move || {
                if let Some(this) = weak.borrow().upgrade() {
                    run(&this);
                }
            }
        };
        let reset = ui::action("Reset", on(Self::reload));
        let apply = ui::primary("Apply", on(Self::try_out));
        shell.tools.append(&reset);
        shell.tools.append(&apply);
        let question = ui::wide_label("", &[]);
        let bar = ui::hbox(
            8,
            &[
                question.upcast_ref(),
                ui::action("Go back", on(|this| this.go_back())).upcast_ref(),
                ui::primary("Keep", on(Self::keep)).upcast_ref(),
            ],
        );
        bar.add_css_class("prompt");
        bar.set_visible(false);
        shell.add_below_title(&bar);

        let map = Map::new({
            let weak = weak.clone();
            move |places| {
                if let Some(this) = weak.borrow().upgrade() {
                    for (output, place) in this.wanted.borrow_mut().iter_mut().zip(places) {
                        output.place = place;
                    }
                    this.refresh();
                }
            }
        });
        let root = ui::vbox(10);
        root.append(&map.area);
        let hint = ui::label(
            "Drag the monitors to where they stand on your desk.",
            &["dim"],
        );
        root.append(&hint);
        let list = ui::vbox(8);
        root.append(&list);
        let this = Rc::new(Display {
            root,
            map,
            list,
            cards: RefCell::default(),
            live: RefCell::default(),
            wanted: RefCell::default(),
            old: RefCell::default(),
            left: Cell::default(),
            shown: Cell::default(),
            apply,
            reset,
            bar,
            question,
            notice: notice.clone(),
        });
        weak.replace(Rc::downgrade(&this));
        this.set_shown(false);
        this
    }

    pub fn set_shown(self: &Rc<Self>, shown: bool) {
        self.shown.set(shown);
        if shown && !self.is_asking() {
            self.reload();
        }
        self.show_buttons();
    }

    pub fn is_asking(&self) -> bool {
        self.old.borrow().is_some()
    }

    fn show_buttons(&self) {
        let changed = *self.live.borrow() != *self.wanted.borrow();
        for button in [&self.apply, &self.reset] {
            button.set_visible(self.shown.get());
            button.set_sensitive(changed && !self.is_asking());
        }
        self.root.set_sensitive(!self.is_asking());
    }

    fn reload(self: &Rc<Self>) {
        let outputs = parse(&sway::outputs());
        let names = |outputs: &[Output]| -> Vec<String> {
            outputs.iter().map(|output| output.name.clone()).collect()
        };
        let same = names(&outputs) == names(&self.live.borrow());
        self.live.replace(outputs.clone());
        self.wanted.replace(outputs);
        if !same {
            self.build();
        }
        self.refresh();
    }

    /// The cards, once for each set of monitors.
    fn build(self: &Rc<Self>) {
        ui::clear(&self.list);
        let mut cards = Vec::new();
        for (index, output) in self.wanted.borrow().iter().enumerate() {
            let picker = |name: &str, change: fn(&mut Output, &str)| {
                let weak = Rc::downgrade(self);
                let picker = Picker::new(name, move |choice| {
                    if let Some(this) = weak.upgrade() {
                        this.change(index, |output| change(output, choice));
                    }
                });
                picker.root.set_size_request(220, -1);
                picker.root.set_hexpand(false);
                picker
            };
            let card = Card {
                size: picker("Resolution", |output, size| {
                    // The fastest mode of that size comes first.
                    let mode = output.modes.iter().find(|mode| size_id(**mode) == size);
                    output.mode = mode.copied().unwrap_or(output.mode);
                }),
                rate: picker("Refresh rate", |output, rate| {
                    output.mode.2 = rate.parse().unwrap_or(output.mode.2);
                }),
                scale: picker("Scale", |output, scale| {
                    output.scale = scale.parse().unwrap_or(output.scale);
                }),
                turn: picker("Rotation", |output, turn| output.turn = turn.to_owned()),
            };
            self.list.append(&ui::label(
                &format!("{} \u{b7} {}", output.name, output.model),
                &["section"],
            ));
            self.list.append(&ui::card(&[
                ui::setting("Resolution", "", &card.size.root).upcast_ref(),
                ui::setting("Refresh rate", "", &card.rate.root).upcast_ref(),
                ui::setting("Scale", "The size of text and windows", &card.scale.root).upcast_ref(),
                ui::setting("Rotation", "", &card.turn.root).upcast_ref(),
            ]));
            cards.push(card);
        }
        self.cards.replace(cards);
    }

    fn change(self: &Rc<Self>, index: usize, change: impl FnOnce(&mut Output)) {
        {
            let mut wanted = self.wanted.borrow_mut();
            let Some(output) = wanted.get_mut(index) else {
                return;
            };
            change(output);
            let (width, height) = output.size();
            let mut places: Vec<Place> = wanted.iter().map(|output| output.place).collect();
            if (places[index].width, places[index].height) != (width, height) {
                arrange::resize(&mut places, index, width, height);
                arrange::normalize(&mut places);
                for (output, place) in wanted.iter_mut().zip(places) {
                    output.place = place;
                }
            }
        }
        self.refresh();
    }

    fn refresh(&self) {
        let wanted = self.wanted.borrow();
        let places = wanted
            .iter()
            .map(|output| (output.name.clone(), output.place));
        self.map.show(places.collect());
        for (card, output) in self.cards.borrow().iter().zip(wanted.iter()) {
            let mut sizes: Vec<Choice> = Vec::new();
            for &mode in &output.modes {
                let id = size_id(mode);
                if !sizes.iter().any(|size| size.id == id) {
                    let label = format!("{} \u{d7} {}", mode.0, mode.1);
                    sizes.push(Choice { id, label });
                }
            }
            card.size.show(&sizes, &size_id(output.mode));
            let rates = output
                .modes
                .iter()
                .filter(|mode| size_id(**mode) == size_id(output.mode));
            let rates: Vec<Choice> = rates
                .map(|mode| Choice {
                    id: mode.2.to_string(),
                    label: rate(mode.2),
                })
                .collect();
            card.rate.show(&rates, &output.mode.2.to_string());
            let mut scales = SCALES.to_vec();
            if !scales.contains(&output.scale) {
                scales.push(output.scale);
                scales.sort_by(f64::total_cmp);
            }
            let scales: Vec<Choice> = scales
                .into_iter()
                .map(|scale| Choice {
                    id: scale.to_string(),
                    label: format!("{}%", (scale * 100.0).round()),
                })
                .collect();
            card.scale.show(&scales, &output.scale.to_string());
            let mut turns: Vec<Choice> = TURNS
                .iter()
                .map(|(id, label)| Choice {
                    id: (*id).to_owned(),
                    label: (*label).to_owned(),
                })
                .collect();
            if !turns.iter().any(|turn| turn.id == output.turn) {
                turns.push(Choice {
                    id: output.turn.clone(),
                    label: output.turn.clone(),
                });
            }
            card.turn.show(&turns, &output.turn);
        }
        drop(wanted);
        self.show_buttons();
    }

    fn try_out(self: &Rc<Self>) {
        let wanted = self.wanted.borrow().clone();
        let old = self.live.borrow().clone();
        if let Err(error) = self.send(&wanted) {
            self.notice.show(&error);
            // A part of it may have worked.
            let _ = self.send(&old);
            return;
        }
        self.notice.show("");
        self.old.replace(Some(old));
        self.left.set(SECONDS);
        self.ask();
        self.bar.set_visible(true);
        self.show_buttons();
        let this = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_secs(1), move || {
            let Some(this) = this.upgrade().filter(|this| this.is_asking()) else {
                return glib::ControlFlow::Break;
            };
            this.left.set(this.left.get() - 1);
            if this.left.get() == 0 {
                this.go_back();
                return glib::ControlFlow::Break;
            }
            this.ask();
            glib::ControlFlow::Continue
        });
    }

    fn ask(&self) {
        self.question.set_text(&format!(
            "Keep these settings? Going back in {} s.",
            self.left.get()
        ));
    }

    /// Does nothing unless the question is open.
    pub fn go_back(&self) {
        if let Some(old) = self.old.take() {
            self.notice.report(self.send(&old));
            self.bar.set_visible(false);
            self.show_buttons();
        }
    }

    /// The pointer stays over the same spot of the window, although the monitor
    /// below it may have moved away.
    fn send(&self, outputs: &[Output]) -> Result<(), String> {
        let pointer = pointer_in(&self.root);
        let sent = send(outputs);
        if let Some((x, y)) = pointer
            && let Some((left, top)) = sway::origin(crate::ID)
        {
            let (x, y) = (left + x as i32, top + y as i32);
            let _ = sway::run(&format!("seat - cursor set {x} {y}"));
        }
        sent
    }

    fn keep(self: &Rc<Self>) {
        if self.old.take().is_none() {
            return;
        }
        self.bar.set_visible(false);
        let saved = self.wanted.borrow().iter().try_for_each(|output| {
            let key = format!("output {} mode", output.name);
            store::set(&key, Some(&output.values()))
        });
        self.reload();
        self.notice.report(saved);
    }
}

/// Nothing when the pointer is over another window.
fn pointer_in(widget: &impl IsA<gtk::Widget>) -> Option<(f64, f64)> {
    let surface = widget.native()?.surface()?;
    let pointer = surface.display().default_seat()?.pointer()?;
    let (under, x, y) = pointer.surface_at_position();
    (under? == surface).then_some((x, y))
}

fn size_id(mode: Mode) -> String {
    format!("{}x{}", mode.0, mode.1)
}

fn rate(millihertz: i32) -> String {
    let text = format!("{:.2}", f64::from(millihertz) / 1000.0);
    format!("{} Hz", text.trim_end_matches('0').trim_end_matches('.'))
}

impl Output {
    /// In the units of the layout: after scale and rotation.
    fn size(&self) -> (i32, i32) {
        let scaled = |pixels: i32| (f64::from(pixels) / self.scale).round() as i32;
        let (width, height) = (scaled(self.mode.0), scaled(self.mode.1));
        match self.turn.ends_with("90") || self.turn.ends_with("270") {
            true => (height, width),
            false => (width, height),
        }
    }

    /// What follows "output NAME mode" in the config.
    fn values(&self) -> String {
        let (width, height, rate) = self.mode;
        // A virtual monitor has no rate.
        let rate = match rate {
            0 => String::new(),
            rate => format!("@{:.3}Hz", f64::from(rate) / 1000.0),
        };
        format!(
            "{width}x{height}{rate} position {} {} scale {} transform {}",
            self.place.x, self.place.y, self.scale, self.turn
        )
    }
}

fn send(outputs: &[Output]) -> Result<(), String> {
    outputs.iter().try_for_each(|output| {
        sway::run(&format!("output {} mode {}", output.name, output.values()))
    })
}

fn parse(outputs: &Value) -> Vec<Output> {
    let outputs = outputs.as_array().into_iter().flatten();
    outputs
        .filter(|output| output["active"] == true)
        .filter_map(|output| {
            let number = |value: &Value| value.as_i64().map(|number| number as i32);
            let mode = |mode: &Value| {
                Some((
                    number(&mode["width"])?,
                    number(&mode["height"])?,
                    number(&mode["refresh"])?,
                ))
            };
            let current = mode(&output["current_mode"])?;
            let mut modes: Vec<Mode> = output["modes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(mode)
                .collect();
            if !modes.contains(&current) {
                modes.push(current);
            }
            modes.sort_by_key(|&(width, height, rate)| {
                std::cmp::Reverse((width * height, width, rate))
            });
            modes.dedup();
            let rect = &output["rect"];
            let word = |key: &str| {
                let word = output[key].as_str().unwrap_or_default();
                if word == "Unknown" { "" } else { word }.to_owned()
            };
            Some(Output {
                name: output["name"].as_str()?.to_owned(),
                model: format!("{} {}", word("make"), word("model"))
                    .trim()
                    .to_owned(),
                modes,
                mode: current,
                scale: output["scale"].as_f64().filter(|scale| *scale > 0.0)?,
                turn: output["transform"].as_str().unwrap_or("normal").to_owned(),
                place: Place {
                    x: number(&rect["x"])?,
                    y: number(&rect["y"])?,
                    width: number(&rect["width"])?,
                    height: number(&rect["height"])?,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{parse, rate};

    #[test]
    fn reads_and_writes_a_monitor() {
        let json = r#"[{"name":"DP-1","make":"LG","model":"Wide","active":true,
            "current_mode":{"width":2560,"height":1080,"refresh":59978},
            "modes":[{"width":1920,"height":1080,"refresh":60000},
                     {"width":2560,"height":1080,"refresh":59978},
                     {"width":2560,"height":1080,"refresh":74991}],
            "scale":1.25,"transform":"normal","rect":{"x":0,"y":0,"width":2048,"height":864}},
            {"name":"HDMI-A-2","active":false}]"#;
        let mut outputs = parse(&serde_json::from_str(json).unwrap());
        assert_eq!(outputs.len(), 1);
        let output = &mut outputs[0];
        assert_eq!(output.modes[0], (2560, 1080, 74991));
        assert_eq!(output.size(), (2048, 864));
        assert_eq!(
            output.values(),
            "2560x1080@59.978Hz position 0 0 scale 1.25 transform normal"
        );
        output.turn = "270".into();
        assert_eq!(output.size(), (864, 2048));
        assert_eq!(rate(59978), "59.98 Hz");
        assert_eq!(rate(60000), "60 Hz");
    }
}
