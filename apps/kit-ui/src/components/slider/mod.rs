//! A number that need not be exact.

use gtk::prelude::{AccessibleExtManual, Cast, RangeExt, WidgetExt};

use super::text::label;
use crate::layout::hbox;

pub fn slider(name: &str, least: f64, most: f64, step: f64) -> gtk::Scale {
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, least, most, step);
    scale.update_property(&[gtk::accessible::Property::Label(name)]);
    scale
}

/// A slider with its number beside it.
pub struct NumberSlider {
    pub root: gtk::Box,
    pub scale: gtk::Scale,
}

impl NumberSlider {
    /// `changed` gets the number as it is shown, rounded to the step.
    pub fn new(
        name: &str,
        (least, most, step): (f64, f64, f64),
        changed: impl Fn(String) + 'static,
    ) -> Self {
        let digits = if step < 1.0 { 1 } else { 0 };
        let scale = slider(name, least, most, step);
        scale.set_size_request(220, -1);
        let value = label("", &[]);
        value.set_width_chars(5);
        value.set_xalign(1.0);
        scale.connect_value_changed({
            let value = value.clone();
            move |scale| {
                // Without a minus before the zero.
                let step = (scale.value() / step).round() * step + 0.0;
                let text = format!("{step:.digits$}");
                value.set_text(&text);
                changed(text);
            }
        });
        let root = hbox(8, &[scale.upcast_ref(), value.upcast_ref()]);
        NumberSlider { root, scale }
    }
}
