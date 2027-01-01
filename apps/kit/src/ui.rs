//! Small widget helpers.

use gtk::pango::EllipsizeMode;
use gtk::prelude::{AccessibleExtManual, BoxExt, ButtonExt, Cast, IsA, WidgetExt};

pub fn vbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

pub fn hbox(spacing: i32, children: &[&gtk::Widget]) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, spacing);
    for child in children {
        row.append(*child);
    }
    row
}

pub fn card(children: &[&gtk::Widget]) -> gtk::Box {
    let card = vbox(8);
    card.add_css_class("card");
    for child in children {
        card.append(*child);
    }
    card
}

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .css_classes(classes)
        .build()
}

/// A label that takes the free width and shortens its text to fit.
pub fn wide_label(text: &str, classes: &[&str]) -> gtk::Label {
    let label = label(text, classes);
    label.set_hexpand(true);
    label.set_ellipsize(EllipsizeMode::End);
    label
}

/// A full-width button for one of several choices, with a mark on the current.
pub fn choice_row(text: &str, current: bool) -> gtk::Button {
    let mark = label(if current { "\u{f00c}" } else { "" }, &["mark"]);
    let name = wide_label(text, &[]);
    let button = gtk::Button::builder()
        .child(&hbox(10, &[name.upcast_ref(), mark.upcast_ref()]))
        .tooltip_text(text)
        .css_classes(["row"])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(text)]);
    set_class(&button, "selected", current);
    button
}

pub fn action(text: &str, on_click: impl Fn() + 'static) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(text)
        .valign(gtk::Align::Center)
        .css_classes(["action"])
        .build();
    button.connect_clicked(move |_| on_click());
    button
}

pub fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

pub fn clear(list: &gtk::Box) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

/// A setting: its name, a few words about it, and what changes it.
pub fn setting(name: &str, detail: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let words = vbox(1);
    words.set_valign(gtk::Align::Center);
    words.append(&wide_label(name, &[]));
    if !detail.is_empty() {
        let detail = wide_label(detail, &["dim"]);
        detail.set_tooltip_text(Some(&detail.text()));
        words.append(&detail);
    }
    control.set_valign(gtk::Align::Center);
    hbox(16, &[words.upcast_ref(), control.upcast_ref()])
}

/// The button for what most people want to do here.
pub fn primary(text: &str, on_click: impl Fn() + 'static) -> gtk::Button {
    let button = action(text, on_click);
    button.set_css_classes(&["primary"]);
    button
}
