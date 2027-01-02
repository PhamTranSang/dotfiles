//! Month calendar that drops down from the clock.

use std::rc::Rc;

use gtk::glib;
use gtk::prelude::{BoxExt, WidgetExt};
use kit_ui::{self as ui, Calendar, Note};

use super::popups;
use crate::services::lunar::{self, Lunar};

pub fn open(app: &gtk::Application) {
    let (content, calendar) = build();
    let window = popups(app).open(&content, || true);
    calendar.follow_keys(&window);
}

/// The calendar below the date of today.
pub fn build() -> (gtk::Box, Rc<Calendar>) {
    let today = glib::DateTime::now_local().expect("the local time is available");
    let lunar = lunar::from_solar(today.ymd()).map(|Lunar { day, month, leap }| {
        let leap = if leap { " (leap month)" } else { "" };
        format!("Lunar {day}/{month}{leap}")
    });
    let calendar = Calendar::new(lunar_note);
    let content = ui::vbox(12);
    content.append(&ui::headline(
        &format(&today, "%A"),
        &format(&today, "%-d %B %Y"),
        lunar.as_deref(),
    ));
    content.append(&calendar.root);
    ui::panel(&content);
    content.set_halign(gtk::Align::Center);
    calendar.follow_wheel(&content);
    (content, calendar)
}

fn format(date: &glib::DateTime, format: &str) -> String {
    date.format(format).map(Into::into).unwrap_or_default()
}

fn lunar_note(day: &glib::DateTime) -> Option<Note> {
    let lunar = lunar::from_solar(day.ymd())?;
    Some(Note {
        text: lunar_text(lunar),
        // The new and the full moon stand out.
        strong: matches!(lunar.day, 1 | 15),
    })
}

/// Names the month only on its first day; "+" marks a leap month.
fn lunar_text(Lunar { day, month, leap }: Lunar) -> String {
    match (day, leap) {
        (1, false) => format!("1/{month}"),
        (1, true) => format!("1/{month}+"),
        _ => day.to_string(),
    }
}
