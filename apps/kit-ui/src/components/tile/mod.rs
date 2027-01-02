//! Large buttons for a screen that shows nothing else.

use gtk::prelude::{BoxExt, ButtonExt, ObjectExt, WidgetExt};

use super::set_class;
use super::text::label;
use crate::layout::vbox;

/// An icon, a name, and the key that does the same. `danger` gives it the color
/// of what cannot be undone.
pub fn tile(
    icon: &str,
    name: &str,
    key: char,
    danger: bool,
    on_click: impl Fn() + 'static,
) -> gtk::Button {
    let content = vbox(8);
    content.set_valign(gtk::Align::Center);
    for (text, class) in [
        (icon, "glyph"),
        (name, "name"),
        (&*key.to_uppercase().to_string(), "key"),
    ] {
        let label = label(text, &[class]);
        label.set_xalign(0.5);
        content.append(&label);
    }
    let button = gtk::Button::builder()
        .child(&content)
        .css_classes(["tile"])
        .build();
    set_class(&button, "danger", danger);
    button.connect_clicked(move |_| on_click());
    // Mouse and keyboard share one highlight.
    let hover = gtk::EventControllerMotion::new();
    hover.connect_enter({
        let button = button.downgrade();
        move |_, _, _| {
            if let Some(button) = button.upgrade() {
                button.grab_focus();
            }
        }
    });
    button.add_controller(hover);
    button
}

/// One line of tiles in the middle.
pub fn tiles(tiles: impl IntoIterator<Item = gtk::Button>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    row.set_halign(gtk::Align::Center);
    row.set_valign(gtk::Align::Center);
    for tile in tiles {
        row.append(&tile);
    }
    row
}
