//! A line for a thing with a state, such as a device, and what can be done with it.

use gtk::prelude::{BoxExt, Cast, WidgetExt};

use super::set_class;
use super::text::{label, wide_label};
use crate::layout::{hbox, vbox};

/// An `active` one stands out.
pub fn item_row(
    icon: &str,
    name: &str,
    state: &str,
    active: bool,
    buttons: &[gtk::Button],
) -> gtk::Box {
    let text = vbox(0);
    text.append(&wide_label(name, &[]));
    text.append(&wide_label(state, &["dim", "state"]));
    let icon = label(icon, &["icon"]);
    let row = hbox(10, &[icon.upcast_ref(), text.upcast_ref()]);
    for button in buttons {
        row.append(button);
    }
    row.add_css_class("item");
    set_class(&row, "active", active);
    row
}
