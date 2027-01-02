//! The card for cables.

use std::rc::Rc;

use gtk::prelude::{BoxExt, WidgetExt};
use kit_ui as ui;

use super::{Network, View, details, note, row};
use crate::models::network::State;

impl Network {
    pub(super) fn render_wired(self: &Rc<Self>, view: &View) {
        ui::clear(&self.wired);
        self.wired
            .set_visible(!view.nm.running || !view.nm.wired.is_empty());
        if !view.nm.running {
            self.wired
                .append(&ui::label("NetworkManager is not running", &["dim"]));
        }
        for link in &view.nm.wired {
            let state = match link.state {
                State::Unavailable => "Cable not plugged in",
                State::Disconnected => "Not connected",
                State::Connecting => "Connecting…",
                State::Connected => "Connected",
            };
            let mut state = note(view, &link.device, state);
            if self.compact
                && !view.notes.contains_key(&link.device)
                && link.state == State::Connected
                && let Some(ip) = &link.ip
            {
                state = ip.address.split('/').next().unwrap_or_default().to_owned();
            }
            let mut buttons = Vec::new();
            if link.connection.is_some() && !self.compact {
                buttons.push(self.edit_button(&link.device, link));
            }
            let connected = matches!(link.state, State::Connected | State::Connecting);
            if link.state != State::Unavailable {
                let (this, link) = (self.clone(), link.clone());
                let text = if connected { "Disconnect" } else { "Connect" };
                buttons.push(ui::action(text, move || {
                    if connected {
                        this.disconnect(&link.device, &link.device);
                    } else {
                        this.connect(&link.device, link.connection.as_deref(), &link.device, "/");
                    }
                }));
            }
            let name = if view.nm.wired.len() > 1 {
                format!("Wired ({})", link.interface)
            } else {
                "Wired".to_owned()
            };
            self.wired
                .append(&row(view, "\u{f0200}", &name, &state, connected, &buttons));
            self.form.place(&link.device, &self.wired);
            if !self.compact
                && link.state == State::Connected
                && let Some(details) = details(link)
            {
                self.wired.append(&details);
            }
        }
    }
}
