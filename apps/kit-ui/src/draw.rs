//! Shapes that several components draw.

use gtk::prelude::GdkCairoContextExt;
use gtk::{cairo, gdk};

/// The outline of a box with round corners.
pub fn round(cr: &cairo::Context, at: (f64, f64), size: (f64, f64), radius: f64) {
    use std::f64::consts::FRAC_PI_2;
    let (left, top) = (at.0 + radius, at.1 + radius);
    let (right, bottom) = (at.0 + size.0 - radius, at.1 + size.1 - radius);
    cr.new_sub_path();
    cr.arc(right, top, radius, -FRAC_PI_2, 0.0);
    cr.arc(right, bottom, radius, 0.0, FRAC_PI_2);
    cr.arc(left, bottom, radius, FRAC_PI_2, 2.0 * FRAC_PI_2);
    cr.arc(left, top, radius, 2.0 * FRAC_PI_2, 3.0 * FRAC_PI_2);
    cr.close_path();
}

pub fn fill(cr: &cairo::Context, color: &str) {
    if let Ok(color) = gdk::RGBA::parse(color) {
        cr.set_source_color(&color);
        report(cr.fill());
    }
}

/// A picture that fails is no reason to stop.
pub fn report(drawn: Result<(), cairo::Error>) {
    if let Err(error) = drawn {
        eprintln!("kit-ui: cannot draw: {error}");
    }
}
