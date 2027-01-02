//! A mute button, a volume slider and the volume in percent.

use std::cell::{Cell, RefCell};
use std::pin::Pin;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::{AccessibleExtManual, ButtonExt, Cast, RangeExt, WidgetExt};

use super::set_class;
use super::slider::slider;
use super::text::label;
use crate::layout::hbox;

/// Sends a level to where it belongs.
type Send = Box<dyn Fn(u32) -> Pin<Box<dyn Future<Output = ()>>>>;

pub struct Level {
    pub root: gtk::Box,
    icon: gtk::Label,
    mute: gtk::Button,
    scale: gtk::Scale,
    percent: gtk::Label,
    /// Shown when on and when muted.
    icons: [&'static str; 2],
    send: Send,
    /// Set while the slider is moved by us and not by the user.
    syncing: Cell<bool>,
    sending: Cell<bool>,
    wanted: Cell<Option<u32>>,
    on_sent: RefCell<Option<Box<dyn Fn()>>>,
}

impl Level {
    /// `icons` are for on and for muted. `send` may take its time: while it runs,
    /// only the latest level waits for its turn.
    pub fn new<F>(
        name: &str,
        icons: [&'static str; 2],
        mute: impl Fn() + 'static,
        send: impl Fn(u32) -> F + 'static,
    ) -> Rc<Self>
    where
        F: Future<Output = ()> + 'static,
    {
        let icon = label(icons[0], &["icon"]);
        let button = gtk::Button::builder().child(&icon).build();
        button.connect_clicked(move |_| mute());
        let scale = slider(name, 0.0, 100.0, 5.0);
        scale.set_hexpand(true);
        let percent = label("", &[]);
        percent.set_width_chars(4);
        percent.set_xalign(1.0);
        let level = Rc::new(Self {
            root: hbox(
                10,
                &[
                    button.upcast_ref(),
                    scale.upcast_ref(),
                    percent.upcast_ref(),
                ],
            ),
            icon,
            mute: button,
            scale,
            percent,
            icons,
            send: Box::new(move |level| Box::pin(send(level))),
            syncing: Cell::default(),
            sending: Cell::default(),
            wanted: Cell::default(),
            on_sent: RefCell::default(),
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

    fn set_volume(self: &Rc<Self>, volume: u32) {
        self.percent.set_text(&format!("{volume}%"));
        self.wanted.set(Some(volume));
        if self.sending.replace(true) {
            return;
        }
        let level = self.clone();
        glib::spawn_future_local(async move {
            while let Some(volume) = level.wanted.take() {
                (level.send)(volume).await;
            }
            level.sending.set(false);
            if let Some(on_sent) = &*level.on_sent.borrow() {
                on_sent();
            }
        });
    }

    /// Shows the level in percent and whether it is muted, or that there is no device.
    pub fn show(&self, state: Option<(u32, bool)>) {
        self.mute.set_sensitive(state.is_some());
        self.scale.set_sensitive(state.is_some());
        let Some((volume, muted)) = state else {
            self.icon.set_text(self.icons[1]);
            self.percent.set_text("--");
            return;
        };
        // While the user drags, the slider is ahead of what is reported.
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
        set_class(&self.scale, "muted", muted);
        set_class(&self.icon, "muted", muted);
    }
}
