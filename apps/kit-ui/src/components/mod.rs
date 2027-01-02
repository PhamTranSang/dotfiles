//! The parts that pages are made of. Each has its style in a file beside it.

pub mod app_icon;
pub mod box_map;
pub mod button;
pub mod calendar;
pub mod card;
pub mod chart;
pub mod chart_list;
pub mod color_picker;
pub mod dropdown;
pub mod dropper;
pub mod entry;
pub mod facts;
pub mod form;
pub mod gallery;
pub mod inline_form;
pub mod item_row;
pub mod level;
pub mod menu_picker;
pub mod meter;
pub mod notice;
pub mod prompt;
pub mod slider;
pub mod swatches;
pub mod switch;
pub mod table;
pub mod text;
pub mod tile;

use gtk::prelude::{IsA, WidgetExt};

pub fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}
