//! Buttons: one that stands out, a plain one, and those with a picture.

use gtk::prelude::{AccessibleExtManual, ButtonExt, Cast, IsA, WidgetExt};

use super::set_class;
use super::text::{label, wide_label};
use crate::layout::hbox;

#[derive(Clone, Copy)]
pub enum Kind {
    /// What most people want to do here.
    Primary,
    Action,
}

/// As high as its neighbors, such as an entry. See also `action` and `primary`.
pub fn button(text: &str, kind: Kind) -> gtk::Button {
    let class = match kind {
        Kind::Primary => "primary",
        Kind::Action => "action",
    };
    gtk::Button::builder()
        .label(text)
        .css_classes([class])
        .build()
}

pub fn action(text: &str, on_click: impl Fn() + 'static) -> gtk::Button {
    clicked(button(text, Kind::Action), on_click)
}

/// The button for what most people want to do here.
pub fn primary(text: &str, on_click: impl Fn() + 'static) -> gtk::Button {
    clicked(button(text, Kind::Primary), on_click)
}

fn clicked(button: gtk::Button, on_click: impl Fn() + 'static) -> gtk::Button {
    button.set_valign(gtk::Align::Center);
    button.connect_clicked(move |_| on_click());
    button
}

/// Says in words what a button does, for those who do not see its row.
pub fn describe(button: &gtk::Button, text: &str) {
    button.update_property(&[gtk::accessible::Property::Label(text)]);
}

/// Shows an icon or a picture; `name` says in words what it is.
pub fn picture_button(child: &impl IsA<gtk::Widget>, name: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .child(child)
        .tooltip_text(name)
        .build();
    describe(&button, name);
    button
}

/// A full-width button for one of several choices, with a mark on the current.
pub fn choice_row(text: &str, current: bool) -> gtk::Button {
    let mark = label(if current { "\u{f00c}" } else { "" }, &["mark"]);
    let name = wide_label(text, &[]);
    let content = hbox(10, &[name.upcast_ref(), mark.upcast_ref()]);
    let button = picture_button(&content, text);
    button.add_css_class("row");
    set_class(&button, "selected", current);
    button
}
