//! A row of colors to choose from, and a button for any other.

use std::rc::Rc;

use gtk::prelude::{
    AccessibleExtManual, BoxExt, ButtonExt, DrawingAreaExtManual, GdkCairoContextExt, WidgetExt,
};

use super::color_picker::ColorPicker;
use super::gallery::mark;
use super::set_class;
use crate::draw::{fill, report, round};
use crate::layout::hbox;

/// Those that one click is enough for.
const COLORS: [(&str, &str); 9] = [
    ("Amber", "#f0a040"),
    ("Red", "#f2666c"),
    ("Pink", "#f08cc0"),
    ("Purple", "#b48cf2"),
    ("Blue", "#5b9cf5"),
    ("Arch blue", "#1793d1"),
    ("Teal", "#4cc2b0"),
    ("Green", "#8fc866"),
    ("Yellow", "#ffd43e"),
];
/// Instead of a color.
pub const ORIGINAL: &str = "";

pub struct Swatches {
    pub root: gtk::Box,
    buttons: Vec<(String, gtk::Button)>,
    other: Rc<ColorPicker>,
}

impl Swatches {
    /// `original` is the name of the first one, `ORIGINAL`.
    pub fn new(
        original: &str,
        more: &[(&str, &'static str)],
        pick: Rc<impl Fn(&str) + 'static>,
    ) -> Self {
        let root = hbox(2, &[]);
        let mut buttons = Vec::new();
        for (name, color) in [(original, ORIGINAL)].iter().chain(more).chain(&COLORS) {
            let button = gtk::Button::builder()
                .tooltip_text(*name)
                .css_classes(["swatch"])
                .build();
            button.update_property(&[gtk::accessible::Property::Label(name)]);
            if color.is_empty() {
                button.set_label("Auto");
            } else {
                button.set_child(Some(&dot(color)));
            }
            let (pick, color) = (pick.clone(), (*color).to_owned());
            button.connect_clicked({
                let color = color.clone();
                move |_| pick(&color)
            });
            root.append(&button);
            buttons.push((color, button));
        }
        let other = ColorPicker::new(move |color| pick(color));
        root.append(&other.root);
        Swatches {
            root,
            buttons,
            other,
        }
    }

    pub fn show(&self, color: Option<&str>, original: &str) {
        let id = color.unwrap_or(ORIGINAL);
        mark(&self.buttons, id);
        let listed = self.buttons.iter().any(|(known, _)| known == id);
        set_class(&self.other.root, "selected", !listed);
        self.other.set(color.unwrap_or(original));
    }
}

fn dot(color: &'static str) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(18)
        .content_height(18)
        .build();
    area.set_draw_func(move |area, cr, width, height| {
        let size = (f64::from(width), f64::from(height));
        round(cr, (0.0, 0.0), size, size.0 / 2.0);
        fill(cr, color);
        // Black on a dark theme would not show.
        let (x, y) = (size.0 - 1.0, size.1 - 1.0);
        round(cr, (0.5, 0.5), (x, y), x / 2.0);
        let ring = area.color();
        cr.set_source_color(&ring.with_alpha(0.3));
        cr.set_line_width(1.0);
        report(cr.stroke());
    });
    area
}
