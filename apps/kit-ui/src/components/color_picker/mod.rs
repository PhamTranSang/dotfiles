//! A button that opens a color wheel with sliders, like the one of macOS.

mod color;
mod paint;
mod strip;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk::prelude::{
    AccessibleExtManual, BoxExt, ButtonExt, Cast, DrawingAreaExtManual, EditableExt, EntryExt,
    GestureDragExt, PopoverExt, WidgetExt,
};
use gtk::{gdk, glib};

use super::button::picture_button;
use super::dropper;
use super::entry::entry;
use super::text::label;
use crate::draw::report;
use crate::layout::{hbox, vbox};
use color::{Color, parse};
use paint::draw_swatch;
use strip::{FocusWithin, Strip};

const WHEEL: i32 = 196;
/// The mark on the wheel has to fit beside it.
const MARGIN: f64 = 6.0;
/// A change counts once the hand rests: a pointer in a new color takes a while.
const REST: Duration = Duration::from_millis(300);

/// Until a window is off the screen.
const GONE: Duration = Duration::from_millis(150);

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
            let hex = entry("Hex code", "");
            hex.set_max_length(7);
            hex.set_width_chars(8);
            hex.set_max_width_chars(8);
            hex.set_hexpand(true);
            hex.connect_changed({
                let weak = weak.clone();
                move |hex| {
                    if let (Some(this), Some(rgb)) = (weak.upgrade(), parse(&hex.text())) {
                        this.change(|color| Color::from_rgb(rgb).or(color));
                    }
                }
            });

            let take = picture_button(
                &label("\u{f1fb}", &["icon"]),
                "Take a color from the screen",
            );
            take.set_valign(gtk::Align::Center);
            take.set_visible(dropper::is_there());
            take.connect_clicked({
                let weak = weak.clone();
                move |_| {
                    if let Some(this) = weak.upgrade() {
                        this.take_from_screen();
                    }
                }
            });

            let content = vbox(8);
            content.add_css_class("colors");
            content.append(&wheel);
            content.append(&value.line);
            for part in &parts {
                content.append(&part.line);
            }
            let last = hbox(
                10,
                &[
                    swatches[1].upcast_ref(),
                    label("Hex", &["dim"]).upcast_ref(),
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
                .css_classes(["color-button"])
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
}
