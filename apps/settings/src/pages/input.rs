//! Keyboard & mouse page. Changes work at once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::{BoxExt, Cast, RangeExt, WidgetExt};
use kit_ui::{self as ui, Notice, NumberSlider};

use crate::services::input;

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

/// Shows one setting of a kind of device.
struct Control {
    device: &'static str,
    setting: &'static str,
    widget: Widget,
}

enum Widget {
    Scale(gtk::Scale),
    Switch(gtk::Switch),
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
        let try_it = ui::entry("Try the keyboard", "Hold a key here to try it");
        try_it.set_width_request(220);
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
                ),
                this.scale(
                    "keyboard",
                    "Speed",
                    "Letters per second of a held key",
                    "repeat_rate",
                    (5.0, 60.0, 1.0),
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
                ),
                this.switch(
                    device,
                    "Acceleration",
                    "Faster movements go further",
                    "accel_profile",
                ),
                this.switch(
                    device,
                    "Natural scrolling",
                    "The page follows the fingers",
                    "natural_scroll",
                ),
            ];
            if device == "touchpad" {
                rows.push(this.switch(device, "Tap to click", "", "tap"));
                rows.push(this.switch(device, "Off while typing", "", "dwt"));
            }
            this.group(device, title, &rows);
        }
        this
    }

    fn group(&self, device: &'static str, title: &str, rows: &[gtk::Box]) {
        let title = ui::label(title, &["section"]);
        let card = ui::settings_card(rows);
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
        range: (f64, f64, f64),
    ) -> gtk::Box {
        let weak = Rc::downgrade(self);
        let slider = NumberSlider::new(name, range, move |text| {
            if let Some(this) = weak.upgrade().filter(|this| !this.syncing.get()) {
                // Only the last value while it is dragged.
                if let Some(waiting) = this.waiting.take() {
                    waiting.remove();
                }
                let later = this.clone();
                let wait = Duration::from_millis(250);
                let source = glib::timeout_add_local_once(wait, move || {
                    later.waiting.take();
                    later.notice.report(input::set(device, setting, &text));
                });
                this.waiting.replace(Some(source));
            }
        });
        self.controls.borrow_mut().push(Control {
            device,
            widget: Widget::Scale(slider.scale.clone()),
            setting,
        });
        ui::setting(name, detail, &slider.root)
    }

    fn switch(
        self: &Rc<Self>,
        device: &'static str,
        name: &str,
        detail: &str,
        setting: &'static str,
    ) -> gtk::Box {
        let switch = ui::switch(name);
        let weak = Rc::downgrade(self);
        switch.connect_active_notify(move |switch| {
            if let Some(this) = weak.upgrade().filter(|this| !this.syncing.get()) {
                let on = switch.is_active();
                this.notice.report(input::switch(device, setting, on));
            }
        });
        self.controls.borrow_mut().push(Control {
            device,
            widget: Widget::Switch(switch.clone()),
            setting,
        });
        ui::setting(name, detail, &switch)
    }

    pub fn reload(&self) {
        let devices = input::read();
        for (device, widgets) in self.groups.borrow().iter() {
            for widget in widgets {
                widget.set_visible(devices.has(device));
            }
        }
        self.syncing.set(true);
        for control in self.controls.borrow().iter() {
            let value = devices.value(control.device, control.setting);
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
