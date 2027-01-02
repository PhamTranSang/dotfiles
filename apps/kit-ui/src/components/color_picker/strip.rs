//! A slider on its colors.

use std::rc::Weak;

use gtk::prelude::{BoxExt, DrawingAreaExtManual, EditableExt, EntryExt, RangeExt, WidgetExt};
use gtk::{cairo, gdk};

use super::ColorPicker;
use super::color::Color;
use crate::components::entry::entry;
use crate::components::slider::slider;
use crate::components::text::label;
use crate::draw::{report, round};
use crate::layout::hbox;

/// A slider on its colors, and its number for red, green and blue.
pub(super) struct Strip {
    pub(super) line: gtk::Box,
    pub(super) scale: gtk::Scale,
    pub(super) colors: gtk::DrawingArea,
    pub(super) number: Option<gtk::Entry>,
}

impl Strip {
    pub(super) fn new(
        name: &str,
        letter: &str,
        picker: &Weak<ColorPicker>,
        change: impl Fn(Color, f32) -> Color + Clone + 'static,
    ) -> Self {
        let colors = gtk::DrawingArea::builder()
            .content_height(8)
            .valign(gtk::Align::Center)
            .build();
        let scale = slider(name, 0.0, 255.0, 1.0);
        scale.set_hexpand(true);
        scale.connect_value_changed({
            let (picker, change) = (picker.clone(), change.clone());
            move |scale| {
                if let Some(picker) = picker.upgrade() {
                    picker.change(|color| change(color, (scale.value() / 255.0) as f32));
                }
            }
        });
        let both = gtk::Overlay::builder().child(&colors).hexpand(true).build();
        both.add_overlay(&scale);
        both.set_measure_overlay(&scale, true);

        let line = hbox(8, &[]);
        let number = (!letter.is_empty()).then(|| {
            let number = entry(name, "");
            number.set_max_length(3);
            number.set_width_chars(3);
            number.set_max_width_chars(3);
            EntryExt::set_alignment(&number, 1.0);
            number.set_input_purpose(gtk::InputPurpose::Digits);
            let picker = picker.clone();
            number.connect_changed(move |number| {
                if let (Some(picker), Ok(part)) = (picker.upgrade(), number.text().parse::<u8>()) {
                    picker.change(|color| change(color, f32::from(part) / 255.0));
                }
            });
            number
        });
        if let Some(number) = &number {
            let letter = label(letter, &["dim"]);
            letter.set_width_chars(1);
            line.append(&letter);
            line.append(&both);
            line.append(number);
        } else {
            line.append(&both);
        }
        Strip {
            line,
            scale,
            colors,
            number,
        }
    }

    pub(super) fn show(&self, part: f32, ends: [gdk::RGBA; 2]) {
        let byte = (part * 255.0).round() as u8;
        self.scale.set_value(byte.into());
        if let Some(number) = &self.number
            && number.text().parse() != Ok(byte)
            && !number.has_focus_within()
        {
            number.set_text(&byte.to_string());
        }
        self.colors.set_draw_func(move |_, cr, width, height| {
            let (width, height) = (f64::from(width), f64::from(height));
            let colors = cairo::LinearGradient::new(0.0, 0.0, width, 0.0);
            for (at, end) in [0.0, 1.0].into_iter().zip(&ends) {
                let [red, green, blue] = [end.red(), end.green(), end.blue()].map(f64::from);
                colors.add_color_stop_rgb(at, red, green, blue);
            }
            round(cr, (0.0, 0.0), (width, height), height / 2.0);
            report(cr.set_source(&colors).and_then(|()| cr.fill()));
        });
    }
}

pub(super) trait FocusWithin {
    fn has_focus_within(&self) -> bool;
}

impl FocusWithin for gtk::Entry {
    /// The focus is on the text inside of an entry.
    fn has_focus_within(&self) -> bool {
        self.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN)
    }
}
