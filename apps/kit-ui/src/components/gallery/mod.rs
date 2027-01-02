//! Pictures to choose from.

use gtk::gdk;
use gtk::pango::EllipsizeMode;
use gtk::prelude::{BoxExt, DrawingAreaExtManual, IsA, WidgetExt};

use super::button::picture_button;
use super::set_class;
use super::text::label;
use crate::draw::{fill, round};
use crate::layout::vbox;

/// As many in a line as fit, all of the same size.
pub fn gallery(spacing: u32) -> gtk::FlowBox {
    gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(8)
        .homogeneous(true)
        .halign(gtk::Align::Start)
        .column_spacing(spacing)
        .row_spacing(spacing)
        .build()
}

/// A picture with its name below it.
pub fn picture_tile(name: &str, picture: &impl IsA<gtk::Widget>) -> gtk::Button {
    let text = label(name, &["dim"]);
    text.set_xalign(0.5);
    text.set_ellipsize(EllipsizeMode::End);
    text.set_max_width_chars(17);
    let content = vbox(5);
    content.set_size_request(124, -1);
    content.append(picture);
    content.append(&text);
    let button = picture_button(&content, name);
    button.add_css_class("picture");
    button
}

/// The picture itself as the button; its name is a hint.
pub fn thumbnail(
    name: &str,
    picture: Option<&impl IsA<gdk::Paintable>>,
    (width, height): (i32, i32),
) -> gtk::Button {
    let image = gtk::Picture::builder()
        .content_fit(gtk::ContentFit::Cover)
        .overflow(gtk::Overflow::Hidden)
        .build();
    image.set_paintable(picture);
    // The frame sets the size: a picture would ask for its own width.
    let frame = gtk::Box::builder()
        .width_request(width)
        .height_request(height)
        .build();
    let all = gtk::Overlay::builder().child(&frame).build();
    all.add_overlay(&image);
    framed(name, &all)
}

/// Stands among the thumbnails for a choice without a picture.
pub fn text_thumbnail(name: &str, (width, height): (i32, i32)) -> gtk::Button {
    let text = label(name, &["text", "muted"]);
    text.set_xalign(0.5);
    text.set_size_request(width, height);
    framed(name, &text)
}

fn framed(name: &str, child: &impl IsA<gtk::Widget>) -> gtk::Button {
    let button = picture_button(child, name);
    button.set_halign(gtk::Align::Start);
    button.add_css_class("picture");
    button
}

/// Shows which one of several buttons is the current.
pub fn mark(buttons: &[(String, gtk::Button)], current: &str) {
    for (id, button) in buttons {
        set_class(button, "selected", id == current);
    }
}

/// A small window in the colors of a theme, for `picture_tile`. `color` gets the
/// names of `theme`, such as "ground".
pub fn window_sample(color: impl Fn(&str) -> String + 'static) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(124)
        .content_height(62)
        .build();
    area.set_draw_func(move |_, cr, width, height| {
        let (width, height) = (f64::from(width), f64::from(height));
        let boxes = [
            ("ground", 0.0, 0.0, width, height, 6.0),
            ("accent", 7.0, 9.0, 24.0, 5.0, 2.5),
            ("quiet", 7.0, 20.0, 18.0, 4.0, 2.0),
            ("quiet", 7.0, 30.0, 21.0, 4.0, 2.0),
            ("list", 38.0, 5.0, width - 43.0, height - 10.0, 4.0),
            ("text", 45.0, 12.0, 34.0, 4.0, 2.0),
            ("chosen", 45.0, 23.0, width - 57.0, 11.0, 3.0),
            ("accent", 45.0, 41.0, 22.0, 9.0, 3.0),
            ("danger", 73.0, 43.0, 5.0, 5.0, 2.5),
            ("green", 82.0, 43.0, 5.0, 5.0, 2.5),
            ("blue", 91.0, 43.0, 5.0, 5.0, 2.5),
        ];
        for (name, x, y, width, height, radius) in boxes {
            round(cr, (x, y), (width, height), radius);
            fill(cr, &color(name));
        }
    });
    area
}
