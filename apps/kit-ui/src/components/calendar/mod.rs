//! The days of a month, with week numbers and room for a note on each day.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, Cast, EventControllerExt, GridExt, IsA, WidgetExt};
use gtk::{gdk, glib};

use super::button::{action, picture_button};
use super::card::card;
use super::text::{label, wide_label};
use crate::layout::{hbox, vbox};

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
/// Every month fits in six weeks, so the popup never changes its height.
const WEEKS: i32 = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Month {
    year: i32,
    month: i32,
}

impl Month {
    fn of(date: &glib::DateTime) -> Self {
        Month {
            year: date.year(),
            month: date.month(),
        }
    }

    /// Stays in the years 1 to 9998, near the range of `glib::DateTime`.
    fn shift(self, months: i32) -> Self {
        let index = (self.year * 12 + self.month - 1 + months).clamp(12, 9999 * 12 - 1);
        Month {
            year: index / 12,
            month: index % 12 + 1,
        }
    }

    /// The days to show, from the Monday on or before the 1st. In UTC, where
    /// every day has 24 hours.
    fn days(self) -> Vec<glib::DateTime> {
        let first = glib::DateTime::from_utc(self.year, self.month, 1, 0, 0, 0.0)
            .expect("shift keeps the month valid");
        let before = first.day_of_week() - 1;
        (0..WEEKS * 7)
            .filter_map(|day| first.add_days(day - before).ok())
            .collect()
    }
}

fn now() -> glib::DateTime {
    glib::DateTime::now_local().expect("the local time is available")
}

fn format(date: &glib::DateTime, format: &str) -> String {
    date.format(format).map(Into::into).unwrap_or_default()
}

/// A few letters below the number of a day.
pub struct Note {
    pub text: String,
    /// Stands out from the other notes.
    pub strong: bool,
}

/// The note for a day, if it has one.
type NoteOf = Box<dyn Fn(&glib::DateTime) -> Option<Note>>;

pub struct Calendar {
    pub root: gtk::Box,
    shown: Cell<Month>,
    title: gtk::Label,
    grid: gtk::Grid,
    back: gtk::Button,
    note: NoteOf,
}

impl Calendar {
    /// Shows the current month.
    pub fn new(note: impl Fn(&glib::DateTime) -> Option<Note> + 'static) -> Rc<Self> {
        Rc::new_cyclic(|weak: &std::rc::Weak<Self>| {
            let on = |run: fn(&Self)| {
                let weak = weak.clone();
                move || {
                    if let Some(this) = weak.upgrade() {
                        run(&this);
                    }
                }
            };
            let title = wide_label("", &["month"]);
            let grid = gtk::Grid::builder()
                .column_homogeneous(true)
                .row_spacing(2)
                .column_spacing(2)
                .build();
            let back = action("Today", on(Self::show_today));
            let previous = arrow("\u{f0141}", "Previous month", on(|this| this.step(-1)));
            let next = arrow("\u{f0142}", "Next month", on(|this| this.step(1)));
            let bar = hbox(
                4,
                &[
                    title.upcast_ref(),
                    back.upcast_ref(),
                    previous.upcast_ref(),
                    next.upcast_ref(),
                ],
            );
            let root = card(&[bar.upcast_ref(), grid.upcast_ref()]);
            root.add_css_class("calendar");
            let calendar = Calendar {
                root,
                shown: Cell::new(Month::of(&now())),
                title,
                grid,
                back,
                note: Box::new(note),
            };
            calendar.show_today();
            calendar
        })
    }

    fn show(&self, month: Month) {
        self.shown.set(month);
        fill(&self.grid, &self.title, month, &*self.note);
        // Keeps its place, so the arrows beside it do not move.
        let away = month != Month::of(&now());
        self.back.set_opacity(if away { 1.0 } else { 0.0 });
        self.back.set_sensitive(away);
    }

    fn show_today(&self) {
        self.show(Month::of(&now()));
    }

    /// Goes to another month, `months` from the one that is shown.
    fn step(&self, months: i32) {
        self.show(self.shown.get().shift(months));
    }

    /// Lets the mouse wheel over `area` go through the months.
    pub fn follow_wheel(self: &Rc<Self>, area: &impl IsA<gtk::Widget>) {
        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
        );
        let this = self.clone();
        scroll.connect_scroll(move |_, _, dy| {
            if dy != 0.0 {
                this.step(if dy > 0.0 { 1 } else { -1 });
            }
            glib::Propagation::Stop
        });
        area.add_controller(scroll);
    }

    /// Lets the arrow keys go through the months and years.
    pub fn follow_keys(self: &Rc<Self>, window: &impl IsA<gtk::Widget>) {
        let keys = gtk::EventControllerKey::new();
        // Before the window uses the arrow keys to move the focus.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let this = self.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            match key {
                gdk::Key::Left | gdk::Key::Page_Up => this.step(-1),
                gdk::Key::Right | gdk::Key::Page_Down => this.step(1),
                gdk::Key::Up => this.step(-12),
                gdk::Key::Down => this.step(12),
                gdk::Key::Home => this.show_today(),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        window.add_controller(keys);
    }
}

fn arrow(icon: &str, name: &str, on_click: impl Fn() + 'static) -> gtk::Button {
    let icon = label(icon, &["icon"]);
    icon.set_xalign(0.5);
    let button = picture_button(&icon, name);
    button.add_css_class("arrow");
    button.connect_clicked(move |_| on_click());
    button
}

fn fill(
    grid: &gtk::Grid,
    title: &gtk::Label,
    month: Month,
    note: &dyn Fn(&glib::DateTime) -> Option<Note>,
) {
    while let Some(child) = grid.first_child() {
        grid.remove(&child);
    }
    let cell = |text: &str, column: i32, row: i32, classes: &[&str]| {
        let label = label(text, classes);
        label.set_xalign(0.5);
        label.add_css_class("day");
        grid.attach(&label, column, row, 1, 1);
    };
    for (column, name) in (0..).zip(WEEKDAYS) {
        cell(name, column, 0, &["head"]);
    }
    cell("Wk", 7, 0, &["head", "week"]);

    let today = now().ymd();
    for (index, day) in (0..).zip(month.days()) {
        let (column, row) = (index % 7, index / 7 + 1);
        let mut classes = Vec::new();
        if Month::of(&day) != month {
            classes.push("other");
        } else if column >= 5 {
            classes.push("weekend");
        }
        if day.ymd() == today {
            classes.push("today");
        }
        grid.attach(&day_cell(&day, &classes, note(&day)), column, row, 1, 1);
        if column == 0 {
            cell(&day.week_of_year().to_string(), 7, row, &["week"]);
        }
        if index == 15 {
            // Always inside the month that is shown.
            title.set_label(&format(&day, "%B %Y"));
        }
    }
}

/// The day of the month, with its note in small below it.
fn day_cell(day: &glib::DateTime, classes: &[&str], note: Option<Note>) -> gtk::Box {
    let cell = vbox(0);
    cell.set_css_classes(classes);
    cell.add_css_class("day");
    let content = vbox(0);
    content.set_valign(gtk::Align::Center);
    content.set_vexpand(true);
    let line = |text: &str, classes: &[&str]| {
        let label = label(text, classes);
        label.set_xalign(0.5);
        content.append(&label);
    };
    line(&day.day_of_month().to_string(), &[]);
    if let Some(Note { text, strong }) = note {
        line(
            &text,
            if strong {
                &["note", "strong"]
            } else {
                &["note"]
            },
        );
    }
    cell.append(&content);
    cell
}

#[cfg(test)]
mod tests;
