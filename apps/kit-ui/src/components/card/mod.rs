//! A group of things that belong together.

use gtk::prelude::{BoxExt, Cast, IsA, WidgetExt};

use super::text::wide_label;
use crate::layout::{hbox, vbox};

pub fn card(children: &[&gtk::Widget]) -> gtk::Box {
    let card = vbox(8);
    card.add_css_class("card");
    for child in children {
        card.append(*child);
    }
    card
}

/// A card for settings, which stand further apart.
pub fn settings_card(settings: &[gtk::Box]) -> gtk::Box {
    let card = card(&[]);
    card.set_spacing(14);
    for setting in settings {
        card.append(setting);
    }
    card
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
