//! Display page: resolution, scale, rotation and place of each monitor.
//!
//! New settings are tried first. Without an answer the old ones come back, in
//! case the monitor shows nothing with them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use desktop::sway;
use gtk::glib;
use gtk::prelude::{
    BoxExt, Cast, DeviceExt, DisplayExt, IsA, NativeExt, SeatExt, SurfaceExt, WidgetExt,
};
use kit_ui::{self as ui, Area, BoxMap, Choice, Dropdown, Notice, Shell};

use crate::services::monitors::{self, Mode, Output};

const SECONDS: u32 = 15;
const SCALES: [f64; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
const TURNS: [(&str, &str); 4] = [
    ("normal", "Landscape"),
    ("90", "Portrait, turned right"),
    ("180", "Landscape, upside down"),
    ("270", "Portrait, turned left"),
];

/// The lists of one monitor.
struct Card {
    size: Rc<Dropdown>,
    rate: Rc<Dropdown>,
    scale: Rc<Dropdown>,
    turn: Rc<Dropdown>,
}

pub struct Display {
    pub root: gtk::Box,
    map: Rc<BoxMap>,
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
        let bar = ui::prompt(&[
            question.upcast_ref(),
            ui::action("Go back", on(|this| this.go_back())).upcast_ref(),
            ui::primary("Keep", on(Self::keep)).upcast_ref(),
        ]);
        shell.add_below_title(&bar);

        let map = BoxMap::new({
            let weak = weak.clone();
            move |index, x, y| {
                if let Some(this) = weak.borrow().upgrade() {
                    monitors::move_to(&mut this.wanted.borrow_mut(), index, x, y);
                    this.refresh();
                }
            }
        });
        let root = ui::vbox(10);
        root.append(&map.root);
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
        let outputs = monitors::read();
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
                let picker = Dropdown::new(name, move |choice| {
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
        monitors::change(&mut self.wanted.borrow_mut(), index, change);
        self.refresh();
    }

    fn refresh(&self) {
        let wanted = self.wanted.borrow();
        let areas = wanted.iter().map(|output| Area {
            name: output.name.clone(),
            x: output.place.x,
            y: output.place.y,
            width: output.place.width,
            height: output.place.height,
        });
        self.map.show(areas.collect());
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
        let sent = monitors::send(outputs);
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
        let saved = monitors::save(&self.wanted.borrow());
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

#[cfg(test)]
mod tests;
