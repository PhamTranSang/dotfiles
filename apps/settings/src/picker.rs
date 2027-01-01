//! A button that opens a color wheel with sliders, like the one of macOS.

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk::prelude::{
    AccessibleExtManual, BoxExt, ButtonExt, Cast, DrawingAreaExtManual, EditableExt,
    GdkCairoContextExt, GestureDragExt, PopoverExt, RangeExt, WidgetExt,
};
use gtk::{cairo, gdk, glib};
use kit::ui;

use crate::arrange::round;
use crate::{dropper, themes};

const WHEEL: i32 = 196;
/// The mark on the wheel has to fit beside it.
const MARGIN: f64 = 6.0;
/// A change counts once the hand rests: a pointer in a new color takes a while.
const REST: Duration = Duration::from_millis(300);

/// Until a window is off the screen.
const GONE: Duration = Duration::from_millis(150);

/// Hue, saturation and brightness, from 0 to 1. Unlike red, green and blue they
/// keep the hue of black and gray.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Color {
    hue: f32,
    saturation: f32,
    value: f32,
}

/// A slider on its colors, and its number for red, green and blue.
struct Strip {
    line: gtk::Box,
    scale: gtk::Scale,
    colors: gtk::DrawingArea,
    number: Option<gtk::Entry>,
}

pub struct ColorPicker {
    pub root: gtk::MenuButton,
    color: Cell<Color>,
    wheel: gtk::DrawingArea,
    value: Strip,
    parts: [Strip; 3],
    hex: gtk::Entry,
    swatches: [gtk::DrawingArea; 2],
    syncing: Cell<bool>,
    waiting: RefCell<Option<glib::SourceId>>,
    pick: Box<dyn Fn(&str)>,
}

impl Color {
    fn from_rgb([red, green, blue]: [f32; 3]) -> Self {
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

    fn rgb(self) -> [f32; 3] {
        // How far each is from its part of the wheel.
        [5.0, 3.0, 1.0].map(|start| {
            let place = (start + self.hue * 6.0) % 6.0;
            let missing = place.min(4.0 - place).clamp(0.0, 1.0);
            self.value * (1.0 - self.saturation * missing)
        })
    }

    fn rgba(self) -> gdk::RGBA {
        let [red, green, blue] = self.rgb();
        gdk::RGBA::new(red, green, blue, 1.0)
    }

    fn hex(self) -> String {
        themes::hex(&self.rgba())
    }

    /// What has no hue or saturation of its own keeps those of `old`.
    fn or(self, old: Color) -> Color {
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
    fn at(self, x: f64, y: f64) -> Color {
        Color {
            hue: ((-y).atan2(x) / TAU).rem_euclid(1.0) as f32,
            saturation: x.hypot(y).min(1.0) as f32,
            ..self
        }
    }

    fn place(self) -> (f64, f64) {
        let angle = f64::from(self.hue) * TAU;
        let radius = f64::from(self.saturation);
        (angle.cos() * radius, -angle.sin() * radius)
    }
}

/// Such as "#1793d1", also without the "#".
fn parse(text: &str) -> Option<[f32; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    Some([16, 8, 0].map(|shift| (number >> shift & 0xff) as f32 / 255.0))
}

impl ColorPicker {
    /// `pick` gets the color such as `#1793d1`.
    pub fn new(pick: impl Fn(&str) + 'static) -> Rc<Self> {
        Rc::new_cyclic(|weak: &Weak<Self>| {
            let wheel = gtk::DrawingArea::builder()
                .content_width(WHEEL)
                .content_height(WHEEL)
                .halign(gtk::Align::Center)
                .build();
            wheel.set_draw_func({
                let weak = weak.clone();
                let disk = RefCell::new(None);
                move |area, cr, width, _| {
                    if let Some(this) = weak.upgrade() {
                        let drawn = this.draw_wheel(area, cr, f64::from(width), &disk);
                        report(drawn);
                    }
                }
            });
            let drag = gtk::GestureDrag::new();
            drag.connect_drag_begin({
                let weak = weak.clone();
                move |_, x, y| {
                    if let Some(this) = weak.upgrade() {
                        // Away from a number, which does not change while typed.
                        this.value.scale.grab_focus();
                        this.touch_wheel(x, y);
                    }
                }
            });
            drag.connect_drag_update({
                let weak = weak.clone();
                move |drag, x, y| {
                    if let (Some(this), Some(start)) = (weak.upgrade(), drag.start_point()) {
                        this.touch_wheel(start.0 + x, start.1 + y);
                    }
                }
            });
            wheel.add_controller(drag);

            let value = Strip::new("Brightness", "", weak, |color, part| Color {
                value: part,
                ..color
            });
            let parts = [("Red", "R", 0), ("Green", "G", 1), ("Blue", "B", 2)].map(
                |(name, letter, index)| {
                    Strip::new(name, letter, weak, move |color, part| {
                        let mut rgb = color.rgb();
                        rgb[index] = part;
                        Color::from_rgb(rgb).or(color)
                    })
                },
            );

            let swatches = [(30, 18), (44, 28)].map(|(width, height)| {
                let area = gtk::DrawingArea::builder()
                    .content_width(width)
                    .content_height(height)
                    .valign(gtk::Align::Center)
                    .build();
                let weak = weak.clone();
                area.set_draw_func(move |area, cr, width, height| {
                    if let Some(this) = weak.upgrade() {
                        let size = (f64::from(width), f64::from(height));
                        let color = this.color.get().rgba();
                        report(draw_swatch(area, cr, size, &color));
                    }
                });
                area
            });
            let hex = gtk::Entry::builder()
                .max_length(7)
                .width_chars(8)
                .max_width_chars(8)
                .hexpand(true)
                .build();
            hex.update_property(&[gtk::accessible::Property::Label("Hex code")]);
            hex.connect_changed({
                let weak = weak.clone();
                move |hex| {
                    if let (Some(this), Some(rgb)) = (weak.upgrade(), parse(&hex.text())) {
                        this.change(|color| Color::from_rgb(rgb).or(color));
                    }
                }
            });

            let take = gtk::Button::builder()
                .child(&ui::label("\u{f1fb}", &["icon"]))
                .tooltip_text("Take a color from the screen")
                .valign(gtk::Align::Center)
                .visible(dropper::is_there())
                .build();
            take.update_property(&[gtk::accessible::Property::Label(
                "Take a color from the screen",
            )]);
            take.connect_clicked({
                let weak = weak.clone();
                move |_| {
                    if let Some(this) = weak.upgrade() {
                        this.take_from_screen();
                    }
                }
            });

            let content = ui::vbox(8);
            content.add_css_class("colors");
            content.append(&wheel);
            content.append(&value.line);
            for part in &parts {
                content.append(&part.line);
            }
            let last = ui::hbox(
                10,
                &[
                    swatches[1].upcast_ref(),
                    ui::label("Hex", &["dim"]).upcast_ref(),
                    hex.upcast_ref(),
                    take.upcast_ref(),
                ],
            );
            content.append(&last);
            let popover = gtk::Popover::builder().child(&content).build();
            popover.connect_closed({
                let weak = weak.clone();
                move |_| {
                    if let Some(this) = weak.upgrade() {
                        // Shows the color again in place of half a number.
                        this.show();
                        this.tell_now();
                    }
                }
            });
            let root = gtk::MenuButton::builder()
                .child(&swatches[0])
                .popover(&popover)
                .tooltip_text("Another color")
                .valign(gtk::Align::Center)
                .css_classes(["other"])
                .build();
            root.update_property(&[gtk::accessible::Property::Label("Another color")]);
            ColorPicker {
                root,
                color: Cell::default(),
                wheel,
                value,
                parts,
                hex,
                swatches,
                syncing: Cell::default(),
                waiting: RefCell::default(),
                pick: Box::new(pick),
            }
        })
    }

    /// Shows a color without picking it.
    pub fn set(&self, color: &str) {
        // The same one may have a hue that its code does not tell.
        if let Some(rgb) = parse(color)
            && color != self.color.get().hex()
        {
            self.color.set(Color::from_rgb(rgb));
        }
        self.show();
    }

    fn take_from_screen(self: &Rc<Self>) {
        self.root.popdown();
        let this = self.clone();
        glib::spawn_future_local(async move {
            // The wheel must not be in the picture.
            glib::timeout_future(GONE).await;
            dropper::pick(move |color| {
                if let Some(color) = color {
                    let rgb = color.map(|part| f32::from(part) / 255.0);
                    this.change(|old| Color::from_rgb(rgb).or(old));
                }
                // Once the window has the focus again.
                glib::timeout_add_local_once(GONE, move || this.root.popup());
            })
            .await;
        });
    }

    fn touch_wheel(self: &Rc<Self>, x: f64, y: f64) {
        let center = f64::from(self.wheel.width()) / 2.0;
        let radius = center - MARGIN;
        self.change(|color| color.at((x - center) / radius, (y - center) / radius));
    }

    fn change(self: &Rc<Self>, change: impl FnOnce(Color) -> Color) {
        if self.syncing.get() {
            return;
        }
        let old = self.color.get();
        let new = change(old);
        if new == old {
            return;
        }
        self.color.set(new);
        self.show();
        if new.hex() == old.hex() {
            return;
        }
        let this = Rc::downgrade(self);
        let wait = glib::timeout_add_local_once(REST, move || {
            if let Some(this) = this.upgrade() {
                this.waiting.take();
                (this.pick)(&this.color.get().hex());
            }
        });
        if let Some(before) = self.waiting.replace(Some(wait)) {
            before.remove();
        }
    }

    fn tell_now(&self) {
        if let Some(wait) = self.waiting.take() {
            wait.remove();
            (self.pick)(&self.color.get().hex());
        }
    }

    fn show(&self) {
        self.syncing.set(true);
        let color = self.color.get();
        let bright = Color {
            value: 1.0,
            ..color
        };
        self.value
            .show(color.value, [gdk::RGBA::BLACK, bright.rgba()]);
        let rgb = color.rgb();
        for (index, strip) in self.parts.iter().enumerate() {
            let end = |part: f32| {
                let mut rgb = rgb;
                rgb[index] = part;
                gdk::RGBA::new(rgb[0], rgb[1], rgb[2], 1.0)
            };
            strip.show(rgb[index], [end(0.0), end(1.0)]);
        }
        let hex = color.hex();
        // Leaves alone what is being typed, unless it means another color.
        let typing = self.hex.has_focus_within();
        if parse(&self.hex.text()) != parse(&hex) && !typing || self.hex.text().is_empty() {
            self.hex.set_text(&hex);
        }
        self.wheel.queue_draw();
        for swatch in &self.swatches {
            swatch.queue_draw();
        }
        self.syncing.set(false);
    }

    fn draw_wheel(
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

impl Strip {
    fn new(
        name: &str,
        letter: &str,
        picker: &Weak<ColorPicker>,
        change: impl Fn(Color, f32) -> Color + Clone + 'static,
    ) -> Self {
        let colors = gtk::DrawingArea::builder()
            .content_height(8)
            .valign(gtk::Align::Center)
            .build();
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 255.0, 1.0);
        scale.set_hexpand(true);
        scale.update_property(&[gtk::accessible::Property::Label(name)]);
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

        let line = ui::hbox(8, &[]);
        let number = (!letter.is_empty()).then(|| {
            let number = gtk::Entry::builder()
                .max_length(3)
                .width_chars(3)
                .max_width_chars(3)
                .xalign(1.0)
                .input_purpose(gtk::InputPurpose::Digits)
                .build();
            number.update_property(&[gtk::accessible::Property::Label(name)]);
            let picker = picker.clone();
            number.connect_changed(move |number| {
                if let (Some(picker), Ok(part)) = (picker.upgrade(), number.text().parse::<u8>()) {
                    picker.change(|color| change(color, f32::from(part) / 255.0));
                }
            });
            number
        });
        if let Some(number) = &number {
            let letter = ui::label(letter, &["dim"]);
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

    fn show(&self, part: f32, ends: [gdk::RGBA; 2]) {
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

trait FocusWithin {
    fn has_focus_within(&self) -> bool;
}

impl FocusWithin for gtk::Entry {
    /// The focus is on the text inside of an entry.
    fn has_focus_within(&self) -> bool {
        self.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN)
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

fn draw_swatch(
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

fn report(drawn: Result<(), cairo::Error>) {
    if let Err(error) = drawn {
        eprintln!("settings: cannot draw a color: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::{Color, TAU, parse};

    #[test]
    fn reads_codes() {
        assert_eq!(parse("#ff0033"), Some([1.0, 0.0, 0.2]));
        assert_eq!(parse(" FF0033 "), Some([1.0, 0.0, 0.2]));
        for text in ["", "#fff", "#ff003", "#ff00zz", "+f0033", "red"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn every_code_survives_the_wheel() {
        for code in ["#000000", "#ffffff", "#1793d1", "#5b9cf5", "#010203"] {
            let color = Color::from_rgb(parse(code).unwrap());
            assert_eq!(color.hex(), code);
            let (x, y) = color.place();
            assert_eq!(color.at(x, y).hex(), code);
        }
    }

    #[test]
    fn red_is_right_and_green_above() {
        let white = Color {
            value: 1.0,
            ..Color::default()
        };
        assert_eq!(white.at(1.0, 0.0).hex(), "#ff0000");
        // Beyond the edge counts as the edge.
        assert_eq!(white.at(3.0, 0.0).hex(), "#ff0000");
        let third = TAU / 3.0;
        assert_eq!(white.at(third.cos(), -third.sin()).hex(), "#00ff00");
    }

    #[test]
    fn black_keeps_its_hue() {
        let blue = Color::from_rgb([0.0, 0.0, 1.0]);
        let black = Color::from_rgb([0.0; 3]).or(blue);
        assert_eq!(black.hex(), "#000000");
        assert_eq!((black.hue, black.saturation), (blue.hue, 1.0));
    }
}
