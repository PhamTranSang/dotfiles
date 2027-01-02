//! A color as the wheel sees it.

use std::f64::consts::TAU;

use gtk::gdk;

use crate::theme;

/// Hue, saturation and brightness, from 0 to 1. Unlike red, green and blue they
/// keep the hue of black and gray.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Color {
    pub(super) hue: f32,
    pub(super) saturation: f32,
    pub(super) value: f32,
}

impl Color {
    pub(super) fn from_rgb([red, green, blue]: [f32; 3]) -> Self {
        let value = red.max(green).max(blue);
        let range = value - red.min(green).min(blue);
        let sixths = if range == 0.0 {
            0.0
        } else if value == red {
            (green - blue) / range
        } else if value == green {
            (blue - red) / range + 2.0
        } else {
            (red - green) / range + 4.0
        };
        Color {
            hue: (sixths / 6.0).rem_euclid(1.0),
            saturation: if value == 0.0 { 0.0 } else { range / value },
            value,
        }
    }

    pub(super) fn rgb(self) -> [f32; 3] {
        // How far each is from its part of the wheel.
        [5.0, 3.0, 1.0].map(|start| {
            let place = (start + self.hue * 6.0) % 6.0;
            let missing = place.min(4.0 - place).clamp(0.0, 1.0);
            self.value * (1.0 - self.saturation * missing)
        })
    }

    pub(super) fn rgba(self) -> gdk::RGBA {
        let [red, green, blue] = self.rgb();
        gdk::RGBA::new(red, green, blue, 1.0)
    }

    pub(super) fn hex(self) -> String {
        theme::hex(&self.rgba())
    }

    /// What has no hue or saturation of its own keeps those of `old`.
    pub(super) fn or(self, old: Color) -> Color {
        let gray = self.saturation == 0.0 || self.value == 0.0;
        Color {
            hue: if gray { old.hue } else { self.hue },
            saturation: if self.value == 0.0 {
                old.saturation
            } else {
                self.saturation
            },
            ..self
        }
    }

    /// At this place on the wheel, seen from its center, with a radius of 1.
    pub(super) fn at(self, x: f64, y: f64) -> Color {
        Color {
            hue: ((-y).atan2(x) / TAU).rem_euclid(1.0) as f32,
            saturation: x.hypot(y).min(1.0) as f32,
            ..self
        }
    }

    pub(super) fn place(self) -> (f64, f64) {
        let angle = f64::from(self.hue) * TAU;
        let radius = f64::from(self.saturation);
        (angle.cos() * radius, -angle.sin() * radius)
    }
}

/// Such as "#1793d1", also without the "#".
pub(super) fn parse(text: &str) -> Option<[f32; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    Some([16, 8, 0].map(|shift| (number >> shift & 0xff) as f32 / 255.0))
}

#[cfg(test)]
mod tests;
