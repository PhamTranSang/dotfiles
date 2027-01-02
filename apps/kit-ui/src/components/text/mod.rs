//! Lines of text. Their look is a class of text.css, such as "title" or "dim".

use gtk::pango::EllipsizeMode;
use gtk::prelude::{BoxExt, WidgetExt};

use crate::layout::vbox;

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

/// The largest text of a popup, with a small line above and maybe one below.
pub fn headline(over: &str, text: &str, under: Option<&str>) -> gtk::Box {
    let all = vbox(2);
    all.add_css_class("headline");
    all.append(&label(over, &["over"]));
    all.append(&label(text, &["large"]));
    if let Some(under) = under {
        all.append(&label(under, &["muted"]));
    }
    all
}
