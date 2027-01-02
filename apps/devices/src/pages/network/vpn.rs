//! The card for saved VPNs.

use std::rc::Rc;

use gtk::prelude::{BoxExt, WidgetExt};
use kit_ui as ui;

use super::{Network, View, note, row};
use crate::models::network::{State, Vpn};
use crate::services::nm::connect;

impl Network {
    pub(super) fn render_vpns(self: &Rc<Self>, view: &View) {
        ui::clear(&self.vpns);
        self.vpns
            .set_visible(!self.compact && !view.nm.vpns.is_empty());
        for vpn in &view.nm.vpns {
            let (text, state) = match vpn.state {
                State::Connected => ("Disconnect", "Connected"),
                State::Connecting => ("Disconnect", "Connecting…"),
                _ => ("Connect", "Not connected"),
            };
            let button = {
                let (this, vpn) = (self.clone(), vpn.clone());
                ui::action(text, move || this.toggle_vpn(&vpn))
            };
            self.vpns.append(&row(
                view,
                "\u{f0582}",
                &vpn.name,
                &note(view, &vpn.connection, state),
                vpn.state == State::Connected,
                &[button],
            ));
        }
    }

    fn toggle_vpn(self: &Rc<Self>, vpn: &Vpn) {
        let vpn = vpn.clone();
        let progress = if vpn.active.is_some() {
            "Disconnecting…"
        } else {
            "Connecting…"
        };
        self.run(
            &vpn.connection.clone(),
            progress,
            async move |nm| match &vpn.active {
                Some(active) => connect::deactivate(&nm, active).await,
                None => connect::activate(&nm, &vpn.connection, "/", "/").await,
            },
        );
    }
}
