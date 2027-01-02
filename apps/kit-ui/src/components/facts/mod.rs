//! Names with values beside them: to read, or to type in.

use gtk::prelude::{BoxExt, Cast, IsA, WidgetExt};

use super::text::{label, wide_label};
use crate::layout::{hbox, vbox};

/// So that the values stand below each other.
const NAME_WIDTH: i32 = 9;

/// Leaves out what has no value.
pub fn details(facts: &[(&str, &str)]) -> gtk::Box {
    let table = vbox(4);
    table.add_css_class("details");
    for (name, value) in facts.iter().filter(|(_, value)| !value.is_empty()) {
        let value = wide_label(value, &[]);
        value.set_selectable(true);
        table.append(&field(name, &value));
    }
    table
}

/// One line of a form.
pub fn field(name: &str, value: &impl IsA<gtk::Widget>) -> gtk::Box {
    let title = label(name, &["dim"]);
    title.set_width_chars(NAME_WIDTH);
    value.set_hexpand(true);
    hbox(8, &[title.upcast_ref(), value.upcast_ref()])
}
