//! Turns one thing on and off.

use gtk::glib;
use gtk::prelude::{AccessibleExtManual, BoxExt, Cast, ObjectExt, WidgetExt};

use super::text::{label, wide_label};
use crate::layout::{hbox, vbox};

pub fn switch(name: &str) -> gtk::Switch {
    let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
    switch.update_property(&[gtk::accessible::Property::Label(name)]);
    switch
}

/// The top of a card about something that can be off: an icon, the name, its
/// state in words, and a switch.
pub struct SwitchHeader {
    pub root: gtk::Box,
    status: gtk::Label,
    switch: gtk::Switch,
    handler: glib::SignalHandlerId,
}

impl SwitchHeader {
    /// `change` runs when the user wants it on or off. The switch moves there
    /// once `show` says so.
    pub fn new(icon: &str, name: &str, change: impl Fn(bool) + 'static) -> Self {
        let status = wide_label("", &["dim"]);
        let title = vbox(0);
        title.append(&label(name, &["title"]));
        title.append(&status);
        let switch = switch(name);
        let handler = switch.connect_state_set(move |_, on| {
            change(on);
            glib::Propagation::Stop
        });
        let icon = label(icon, &["icon"]);
        let root = hbox(
            10,
            &[icon.upcast_ref(), title.upcast_ref(), switch.upcast_ref()],
        );
        SwitchHeader {
            root,
            status,
            switch,
            handler,
        }
    }

    pub fn show(&self, on: bool) {
        self.switch.block_signal(&self.handler);
        self.switch.set_active(on);
        self.switch.set_state(on);
        self.switch.unblock_signal(&self.handler);
    }

    pub fn set_status(&self, text: &str) {
        self.status.set_text(text);
    }

    pub fn set_sensitive(&self, can_change: bool) {
        self.switch.set_sensitive(can_change);
    }
}
