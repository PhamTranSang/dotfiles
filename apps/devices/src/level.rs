//! A mute button, a volume slider and the volume in percent.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::{AccessibleExtManual, ButtonExt, Cast, RangeExt, WidgetExt};

use crate::pactl::run;
use kit::ui;

pub const SPEAKER: [&str; 2] = ["\u{f057e}", "\u{f0581}"];
pub const MICROPHONE: [&str; 2] = ["\u{f036c}", "\u{f036d}"];

pub struct Level {
    pub root: gtk::Box,
    icon: gtk::Label,
    mute: gtk::Button,
    scale: gtk::Scale,
    percent: gtk::Label,
    /// Shown when on and when muted.
    icons: [&'static str; 2],
    /// What `pactl set-<kind>-volume` changes, such as "sink".
    kind: &'static str,
    target: String,
    /// Set while the slider is moved by us and not by the user.
    syncing: Cell<bool>,
    sending: Cell<bool>,
    wanted: Cell<Option<u32>>,
    on_sent: RefCell<Option<Box<dyn Fn()>>>,
}

impl Level {
    pub fn new(name: &str, icons: [&'static str; 2], kind: &'static str, target: &str) -> Rc<Self> {
        let icon = ui::label(icons[0], &["icon"]);
        let mute = gtk::Button::builder().child(&icon).build();
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 5.0);
        scale.set_hexpand(true);
        scale.update_property(&[gtk::accessible::Property::Label(name)]);
        let percent = ui::label("", &[]);
        percent.set_width_chars(4);
        percent.set_xalign(1.0);
        let level = Rc::new(Self {
            root: ui::hbox(
                10,
                &[mute.upcast_ref(), scale.upcast_ref(), percent.upcast_ref()],
            ),
            icon,
            mute,
            scale,
            percent,
            icons,
            kind,
            target: target.to_owned(),
            syncing: Cell::default(),
            sending: Cell::default(),
            wanted: Cell::default(),
            on_sent: RefCell::default(),
        });
        let weak = Rc::downgrade(&level);
        level.mute.connect_clicked(move |_| {
            if let Some(level) = weak.upgrade() {
                let command = format!("set-{}-mute", level.kind);
                glib::spawn_future_local(run(&["pactl", &command, &level.target, "toggle"]));
            }
        });
        let weak = Rc::downgrade(&level);
        level.scale.connect_value_changed(move |scale| {
            if let Some(level) = weak.upgrade()
                && !level.syncing.get()
            {
                level.set_volume(scale.value().round() as u32);
            }
        });
        level
    }

    /// Called after the user changed the volume, to read the real value.
    pub fn connect_sent(&self, on_sent: impl Fn() + 'static) {
        self.on_sent.replace(Some(Box::new(on_sent)));
    }

    pub fn focus(&self) {
        self.scale.grab_focus();
    }

    /// Runs one `pactl` at a time; while dragging only the latest value matters.
    fn set_volume(self: &Rc<Self>, volume: u32) {
        self.percent.set_text(&format!("{volume}%"));
        self.wanted.set(Some(volume));
        if self.sending.replace(true) {
            return;
        }
        let level = self.clone();
        glib::spawn_future_local(async move {
            let command = format!("set-{}-volume", level.kind);
            while let Some(volume) = level.wanted.take() {
                run(&["pactl", &command, &level.target, &format!("{volume}%")]).await;
            }
            level.sending.set(false);
            if let Some(on_sent) = &*level.on_sent.borrow() {
                on_sent();
            }
        });
    }

    /// Shows the volume and mute state, or that there is no device.
    pub fn show(&self, state: Option<(u32, bool)>) {
        self.mute.set_sensitive(state.is_some());
        self.scale.set_sensitive(state.is_some());
        let Some((volume, muted)) = state else {
            self.icon.set_text(self.icons[1]);
            self.percent.set_text("--");
            return;
        };
        // While the user drags, the slider is ahead of what pactl reports.
        if self.sending.get() {
            return;
        }
        self.syncing.set(true);
        self.scale.set_value(volume.into());
        self.syncing.set(false);
        self.percent.set_text(&format!("{volume}%"));
        self.icon.set_text(self.icons[usize::from(muted)]);
        let action = if muted { "Unmute" } else { "Mute" };
        self.mute.set_tooltip_text(Some(action));
        self.mute
            .update_property(&[gtk::accessible::Property::Label(action)]);
        ui::set_class(&self.scale, "muted", muted);
        ui::set_class(&self.icon, "muted", muted);
    }
}
