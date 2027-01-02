//! A thin bar with a name and a value.

use gtk::prelude::{BoxExt, Cast, WidgetExt};

use super::text::{label, wide_label};
use crate::layout::{hbox, vbox};

pub struct Meter {
    pub root: gtk::Box,
    bar: gtk::ProgressBar,
    value: gtk::Label,
}

impl Meter {
    /// `color` is a name such as "blue".
    pub fn new(name: &str, color: &str) -> Self {
        let value = wide_label("", &["dim"]);
        value.set_xalign(1.0);
        let line = hbox(8, &[label(name, &[]).upcast_ref(), value.upcast_ref()]);
        let bar = gtk::ProgressBar::new();
        bar.add_css_class(color);
        let root = vbox(5);
        root.add_css_class("meter");
        root.append(&line);
        root.append(&bar);
        Meter { root, bar, value }
    }

    /// `part` is from 0 to 1.
    pub fn show(&self, part: f64, value: &str) {
        self.bar.set_fraction(part.clamp(0.0, 1.0));
        self.value.set_label(value);
    }
}
