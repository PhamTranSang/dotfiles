//! Keyboard & mouse page. Changes work at once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::{AccessibleExtManual, BoxExt, Cast, RangeExt, WidgetExt};
use kit::{sway, ui};
use serde_json::Value;

use crate::{Notice, store};

pub struct Input {
    pub root: gtk::Box,
    notice: Notice,
    /// The page follows sway and not the user.
    syncing: Cell<bool>,
    waiting: RefCell<Option<glib::SourceId>>,
    controls: RefCell<Vec<Control>>,
    /// The title and the card of each kind of device.
    groups: RefCell<Vec<(&'static str, [gtk::Widget; 2])>>,
}

/// Reads its value from a device as sway describes it.
struct Control {
    device: &'static str,
    widget: Widget,
    read: fn(&Value) -> Option<f64>,
}

enum Widget {
    Scale(gtk::Scale),
    Switch(gtk::Switch),
}

fn is(value: &Value, on: &str) -> Option<f64> {
    value.as_str().map(|text| f64::from(text == on))
}

impl Input {
    pub fn new(notice: &Notice) -> Rc<Self> {
        let this = Rc::new(Input {
            root: ui::vbox(8),
            notice: notice.clone(),
            syncing: Cell::default(),
            waiting: RefCell::default(),
            controls: RefCell::default(),
            groups: RefCell::default(),
        });
        let try_it = gtk::Entry::builder()
            .placeholder_text("Hold a key here to try it")
            .width_request(220)
            .build();
        this.group(
            "keyboard",
            "Keyboard",
            &[
                this.scale(
                    "keyboard",
                    "Delay",
                    "Before a held key repeats, in milliseconds",
                    "repeat_delay",
                    (150.0, 1000.0, 50.0),
                    |device| device["repeat_delay"].as_f64(),
                ),
                this.scale(
                    "keyboard",
                    "Speed",
                    "Letters per second of a held key",
                    "repeat_rate",
                    (5.0, 60.0, 1.0),
                    |device| device["repeat_rate"].as_f64(),
                ),
                ui::setting("Test", "", &try_it),
            ],
        );
        for (device, title) in [("pointer", "Mouse"), ("touchpad", "Touchpad")] {
            let mut rows = vec![
                this.scale(
                    device,
                    "Speed",
                    "0 is the normal speed",
                    "pointer_accel",
                    (-1.0, 1.0, 0.1),
                    |device| device["libinput"]["accel_speed"].as_f64(),
                ),
                this.switch(
                    device,
                    "Acceleration",
                    "Faster movements go further",
                    "accel_profile",
                    ["flat", "adaptive"],
                    |device| is(&device["libinput"]["accel_profile"], "adaptive"),
                ),
                this.switch(
                    device,
                    "Natural scrolling",
                    "The page follows the fingers",
                    "natural_scroll",
                    ["disabled", "enabled"],
                    |device| is(&device["libinput"]["natural_scroll"], "enabled"),
                ),
            ];
            if device == "touchpad" {
                rows.push(this.switch(
                    device,
                    "Tap to click",
                    "",
                    "tap",
                    ["disabled", "enabled"],
                    |device| is(&device["libinput"]["tap"], "enabled"),
                ));
                rows.push(this.switch(
                    device,
                    "Off while typing",
                    "",
                    "dwt",
                    ["disabled", "enabled"],
                    |device| is(&device["libinput"]["dwt"], "enabled"),
                ));
            }
            this.group(device, title, &rows);
        }
        this
    }

    fn group(&self, device: &'static str, title: &str, rows: &[gtk::Box]) {
        let title = ui::label(title, &["section"]);
        let card = ui::card(&[]);
        card.set_spacing(14);
        for row in rows {
            card.append(row);
        }
        self.root.append(&title);
        self.root.append(&card);
        let widgets = [title.upcast(), card.upcast()];
        self.groups.borrow_mut().push((device, widgets));
    }

    fn scale(
        self: &Rc<Self>,
        device: &'static str,
        name: &str,
        detail: &str,
        setting: &'static str,
        (least, most, step): (f64, f64, f64),
        read: fn(&Value) -> Option<f64>,
    ) -> gtk::Box {
        let digits = if step < 1.0 { 1 } else { 0 };
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, least, most, step);
        scale.set_size_request(220, -1);
        scale.update_property(&[gtk::accessible::Property::Label(name)]);
        let value = ui::label("", &[]);
        value.set_width_chars(5);
        value.set_xalign(1.0);
        let weak = Rc::downgrade(self);
        scale.connect_value_changed({
            let value = value.clone();
            move |scale| {
                // Without a minus before the zero.
                let step = (scale.value() / step).round() * step + 0.0;
                let text = format!("{step:.digits$}");
                value.set_text(&text);
                if let Some(this) = weak.upgrade().filter(|this| !this.syncing.get()) {
                    // Only the last value while it is dragged.
                    if let Some(waiting) = this.waiting.take() {
                        waiting.remove();
                    }
                    let later = this.clone();
                    let wait = Duration::from_millis(250);
                    let source = glib::timeout_add_local_once(wait, move || {
                        later.waiting.take();
                        later.set(device, setting, &text);
                    });
                    this.waiting.replace(Some(source));
                }
            }
        });
        self.controls.borrow_mut().push(Control {
            device,
            widget: Widget::Scale(scale.clone()),
            read,
        });
        ui::setting(
            name,
            detail,
            &ui::hbox(8, &[scale.upcast_ref(), value.upcast_ref()]),
        )
    }

    /// `values` are those for off and on.
    fn switch(
        self: &Rc<Self>,
        device: &'static str,
        name: &str,
        detail: &str,
        setting: &'static str,
        values: [&'static str; 2],
        read: fn(&Value) -> Option<f64>,
    ) -> gtk::Box {
        let switch = gtk::Switch::new();
        switch.update_property(&[gtk::accessible::Property::Label(name)]);
        let weak = Rc::downgrade(self);
        switch.connect_active_notify(move |switch| {
            if let Some(this) = weak.upgrade().filter(|this| !this.syncing.get()) {
                this.set(device, setting, values[usize::from(switch.is_active())]);
            }
        });
        self.controls.borrow_mut().push(Control {
            device,
            widget: Widget::Switch(switch.clone()),
            read,
        });
        ui::setting(name, detail, &switch)
    }

    fn set(&self, device: &str, setting: &str, value: &str) {
        let key = format!("input type:{device} {setting}");
        let result =
            sway::run(&format!("{key} {value}")).and_then(|()| store::set(&key, Some(value)));
        self.notice.report(result);
    }

    pub fn reload(&self) {
        let inputs = sway::inputs();
        // A mouse often counts as two devices, and one of them has no speed.
        let find = |kind: &'static str| {
            let devices = inputs.as_array().into_iter().flatten();
            devices.filter(move |device| {
                // A power button is a keyboard, too; all have the same values.
                device["type"] == kind && (kind == "keyboard" || device["libinput"].is_object())
            })
        };
        for (device, widgets) in self.groups.borrow().iter() {
            for widget in widgets {
                widget.set_visible(find(device).next().is_some());
            }
        }
        self.syncing.set(true);
        for control in self.controls.borrow().iter() {
            let value = find(control.device).find_map(control.read);
            match &control.widget {
                Widget::Scale(scale) => {
                    scale.set_sensitive(value.is_some());
                    scale.set_value(value.unwrap_or(0.0));
                }
                Widget::Switch(switch) => {
                    switch.set_sensitive(value.is_some());
                    switch.set_active(value == Some(1.0));
                }
            }
        }
        self.syncing.set(false);
    }
}
