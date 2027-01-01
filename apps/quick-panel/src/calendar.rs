//! Month calendar that drops down from the clock.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::{
    AccessibleExtManual, BoxExt, ButtonExt, Cast, EventControllerExt, GridExt, WidgetExt,
};
use gtk::{gdk, glib};

use kit::ui;

use crate::lunar::{self, Lunar};
use crate::window;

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

pub fn open(app: &gtk::Application) {
    let (content, keys) = build();
    window::popup(app, &content, || true).add_controller(keys);
}

/// The calendar, and its keys for the window.
pub fn build() -> (gtk::Box, gtk::EventControllerKey) {
    let today = now();
    let shown = Rc::new(Cell::new(Month::of(&today)));

    let title = ui::wide_label("", &["month"]);
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_spacing(2)
        .column_spacing(2)
        .build();
    let back = ui::action("Today", || {});
    let show: Rc<dyn Fn(Month)> = Rc::new({
        let (shown, title, grid, back) = (shown.clone(), title.clone(), grid.clone(), back.clone());
        move |month| {
            shown.set(month);
            fill(&grid, &title, month);
            // Keeps its place, so the arrows beside it do not move.
            let away = month != Month::of(&now());
            back.set_opacity(if away { 1.0 } else { 0.0 });
            back.set_sensitive(away);
        }
    });
    let step: Rc<dyn Fn(i32)> = Rc::new({
        let (shown, show) = (shown.clone(), show.clone());
        move |months| show(shown.get().shift(months))
    });
    back.connect_clicked({
        let show = show.clone();
        move |_| show(Month::of(&now()))
    });
    show(shown.get());

    let previous = arrow("\u{f0141}", "Previous month", -1, &step);
    let next = arrow("\u{f0142}", "Next month", 1, &step);
    let header = ui::vbox(2);
    header.append(&ui::label(&format(&today, "%A"), &["weekday"]));
    header.append(&ui::label(&format(&today, "%-d %B %Y"), &["date"]));
    if let Some(Lunar { day, month, leap }) = lunar::from_solar(today.ymd()) {
        let leap = if leap { " (leap month)" } else { "" };
        header.append(&ui::label(
            &format!("Lunar {day}/{month}{leap}"),
            &["muted"],
        ));
    }
    let bar = ui::hbox(
        4,
        &[
            title.upcast_ref(),
            back.upcast_ref(),
            previous.upcast_ref(),
            next.upcast_ref(),
        ],
    );
    let content = ui::vbox(12);
    content.append(&header);
    content.append(&ui::card(&[bar.upcast_ref(), grid.upcast_ref()]));
    content.add_css_class("panel");
    content.add_css_class("calendar");
    content.set_halign(gtk::Align::Center);
    content.set_valign(gtk::Align::Start);
    content.set_margin_top(8);

    let scroll = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
    );
    scroll.connect_scroll({
        let step = step.clone();
        move |_, _, dy| {
            if dy != 0.0 {
                step(if dy > 0.0 { 1 } else { -1 });
            }
            glib::Propagation::Stop
        }
    });
    content.add_controller(scroll);

    let keys = gtk::EventControllerKey::new();
    // Before the window uses the arrow keys to move the focus.
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        match key {
            gdk::Key::Left | gdk::Key::Page_Up => step(-1),
            gdk::Key::Right | gdk::Key::Page_Down => step(1),
            gdk::Key::Up => step(-12),
            gdk::Key::Down => step(12),
            gdk::Key::Home => show(Month::of(&now())),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    (content, keys)
}

fn arrow(icon: &str, name: &str, months: i32, step: &Rc<dyn Fn(i32)>) -> gtk::Button {
    let icon = ui::label(icon, &["icon"]);
    icon.set_xalign(0.5);
    let button = gtk::Button::builder()
        .child(&icon)
        .tooltip_text(name)
        .css_classes(["arrow"])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    let step = step.clone();
    button.connect_clicked(move |_| step(months));
    button
}

fn fill(grid: &gtk::Grid, title: &gtk::Label, month: Month) {
    while let Some(child) = grid.first_child() {
        grid.remove(&child);
    }
    let cell = |text: &str, column: i32, row: i32, classes: &[&str]| {
        let label = ui::label(text, classes);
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
        grid.attach(&day_cell(&day, &classes), column, row, 1, 1);
        if column == 0 {
            cell(&day.week_of_year().to_string(), 7, row, &["week"]);
        }
        if index == 15 {
            // Always inside the month that is shown.
            title.set_label(&format(&day, "%B %Y"));
        }
    }
}

/// The day of the month, with the lunar day in small below it.
fn day_cell(day: &glib::DateTime, classes: &[&str]) -> gtk::Box {
    let cell = ui::vbox(0);
    cell.set_css_classes(classes);
    cell.add_css_class("day");
    let content = ui::vbox(0);
    content.set_valign(gtk::Align::Center);
    content.set_vexpand(true);
    let line = |text: &str, classes: &[&str]| {
        let label = ui::label(text, classes);
        label.set_xalign(0.5);
        content.append(&label);
    };
    line(&day.day_of_month().to_string(), &[]);
    if let Some(lunar) = lunar::from_solar(day.ymd()) {
        // The new and the full moon stand out.
        let moon = matches!(lunar.day, 1 | 15);
        let classes: &[&str] = if moon { &["lunar", "moon"] } else { &["lunar"] };
        line(&lunar_text(lunar), classes);
    }
    cell.append(&content);
    cell
}

/// Names the month only on its first day; "+" marks a leap month.
fn lunar_text(Lunar { day, month, leap }: Lunar) -> String {
    match (day, leap) {
        (1, false) => format!("1/{month}"),
        (1, true) => format!("1/{month}+"),
        _ => day.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Month, format};

    fn span(year: i32, month: i32) -> (String, String, i32) {
        let days = Month { year, month }.days();
        assert_eq!(days.len(), 42);
        (
            format(&days[0], "%F"),
            format(&days[41], "%F"),
            days[0].week_of_year(),
        )
    }

    #[test]
    fn grid_starts_on_the_monday_before_the_month() {
        // The 1st is a Friday, in the last ISO week of the year before.
        assert_eq!(
            span(2027, 1),
            ("2026-12-28".into(), "2027-02-07".into(), 53)
        );
        // The 1st is a Monday.
        assert_eq!(span(2027, 2), ("2027-02-01".into(), "2027-03-14".into(), 5));
        // The 1st is a Sunday, and the month needs all six weeks.
        assert_eq!(
            span(2027, 8),
            ("2027-07-26".into(), "2027-09-05".into(), 30)
        );
        // Leap day.
        assert_eq!(span(2028, 2), ("2028-01-31".into(), "2028-03-12".into(), 5));
    }

    #[test]
    fn shift_crosses_years_and_stops_at_the_ends() {
        let january = Month {
            year: 2027,
            month: 1,
        };
        assert_eq!(
            january.shift(-1),
            Month {
                year: 2026,
                month: 12
            }
        );
        assert_eq!(
            january.shift(12),
            Month {
                year: 2028,
                month: 1
            }
        );
        let first = january.shift(-100_000);
        assert_eq!(first, Month { year: 1, month: 1 });
        first.days();
        january.shift(200_000).days();
    }
}
