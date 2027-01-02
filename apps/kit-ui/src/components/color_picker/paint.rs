//! Draws the wheel and the swatches.

use std::cell::RefCell;
use std::f64::consts::TAU;

use gtk::prelude::{GdkCairoContextExt, WidgetExt};
use gtk::{cairo, gdk};

use super::color::Color;
use super::{ColorPicker, MARGIN};
use crate::draw::round;

impl ColorPicker {
    pub(super) fn draw_wheel(
        &self,
        area: &gtk::DrawingArea,
        cr: &cairo::Context,
        size: f64,
        disk: &RefCell<Option<(f32, i32, cairo::ImageSurface)>>,
    ) -> Result<(), cairo::Error> {
        let color = self.color.get();
        let scale = area.scale_factor();
        let pixels = size as i32 * scale;
        let mut disk = disk.borrow_mut();
        let old = disk
            .take()
            .filter(|(value, width, _)| *value == color.value && *width == pixels);
        let (.., surface) = match old {
            Some(old) => disk.insert(old),
            None => disk.insert((color.value, pixels, paint_disk(color, pixels, scale)?)),
        };
        cr.save()?;
        cr.scale(1.0 / f64::from(scale), 1.0 / f64::from(scale));
        cr.set_source_surface(&*surface, 0.0, 0.0)?;
        cr.paint()?;
        cr.restore()?;

        let radius = size / 2.0 - MARGIN;
        let (x, y) = color.place();
        let (x, y) = (size / 2.0 + x * radius, size / 2.0 + y * radius);
        cr.arc(x, y, 5.5, 0.0, TAU);
        cr.set_source_color(&color.rgba());
        cr.fill_preserve()?;
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
        cr.set_line_width(3.5);
        cr.stroke_preserve()?;
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.set_line_width(2.0);
        cr.stroke()
    }
}

/// All hues and saturations in this brightness.
fn paint_disk(color: Color, pixels: i32, scale: i32) -> Result<cairo::ImageSurface, cairo::Error> {
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, pixels, pixels)?;
    let stride = surface.stride() as usize;
    let center = f64::from(pixels) / 2.0;
    let radius = center - MARGIN * f64::from(scale);
    {
        let Ok(mut data) = surface.data() else {
            return Err(cairo::Error::SurfaceTypeMismatch);
        };
        for (y, row) in data.chunks_exact_mut(stride).enumerate() {
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (x as f64 + 0.5 - center, y as f64 + 0.5 - center);
                // Half a pixel at the edge is soft.
                let cover = (radius - x.hypot(y) + 0.5).clamp(0.0, 1.0) as f32;
                if cover > 0.0 {
                    let [red, green, blue] = color.at(x / radius, y / radius).rgb();
                    let [alpha, red, green, blue] =
                        [1.0, red, green, blue].map(|part| (part * cover * 255.0).round() as u32);
                    let whole = alpha << 24 | red << 16 | green << 8 | blue;
                    pixel.copy_from_slice(&whole.to_ne_bytes());
                }
            }
        }
    }
    Ok(surface)
}

pub(super) fn draw_swatch(
    area: &gtk::DrawingArea,
    cr: &cairo::Context,
    (width, height): (f64, f64),
    color: &gdk::RGBA,
) -> Result<(), cairo::Error> {
    round(cr, (0.5, 0.5), (width - 1.0, height - 1.0), 5.5);
    cr.set_source_color(color);
    cr.fill_preserve()?;
    // Black on a dark theme would not show.
    cr.set_source_color(&area.color().with_alpha(0.3));
    cr.set_line_width(1.0);
    cr.stroke()
}
