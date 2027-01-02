//! The card for Wi-Fi: the networks around, and to join or forget one.

use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::{BoxExt, WidgetExt};
use kit_ui as ui;

use super::{Network, View, details, note, row};
use crate::models::network::{Link, Network as WifiNetwork, Security, State};
use crate::services::nm::{self, connect};

const SCAN_TIME: Duration = Duration::from_secs(6);

impl Network {
    pub(super) fn render_wifi(self: &Rc<Self>, view: &View) {
        ui::clear(&self.networks);
        let Some(link) = &view.nm.wifi else {
            self.wifi.set_visible(false);
            return;
        };
        self.wifi.set_visible(true);
        let on = view.nm.wifi_enabled;
        self.wifi_header.show(on);

        let in_use = view.nm.networks.iter().find(|network| network.in_use);
        let state = match (on, link.state, in_use) {
            (false, _, _) => "Off".to_owned(),
            (_, State::Connected, Some(network)) => network.name(),
            (_, State::Connected, None) => "Connected".to_owned(),
            (_, State::Connecting, _) => "Connecting…".to_owned(),
            _ => "Not connected".to_owned(),
        };
        self.wifi_header.set_status(&note(view, "wifi", &state));
        self.scroll.set_visible(on);
        if !on {
            return;
        }
        if view.nm.networks.is_empty() && !view.scanning {
            self.networks
                .append(&ui::label("No networks found", &["dim"]));
        }
        for network in &view.nm.networks {
            self.render_network(view, link, network);
        }
        let this = self.clone();
        let text = if view.scanning {
            "Scanning…"
        } else {
            "Scan again"
        };
        let scan = ui::action(text, move || this.scan());
        scan.set_sensitive(!view.scanning);
        scan.set_margin_top(6);
        self.networks.append(&scan);
    }

    fn render_network(self: &Rc<Self>, view: &View, link: &Link, network: &WifiNetwork) {
        let key = network_key(network);
        let connected = network.in_use && link.state == State::Connected;
        let state = match (network.in_use, link.state, &network.saved, network.security) {
            (true, State::Connected, _, _) => "Connected",
            (true, State::Connecting, _, _) => "Connecting…",
            (_, _, Some(_), _) => "Saved",
            (_, _, _, Security::Open) => "Open, no password",
            (_, _, _, Security::Password(_)) => "Needs a password",
            (_, _, _, Security::Unsupported) => "Company login, not supported here",
        };
        let mut buttons = Vec::new();
        if let Some(saved) = network.saved.clone().filter(|_| !self.compact) {
            if network.in_use {
                let link = Link {
                    connection: Some(saved.clone()),
                    ..link.clone()
                };
                buttons.push(self.edit_button(&key, &link));
            }
            let (this, key, name) = (self.clone(), key.clone(), network.name());
            buttons.push(ui::action("Forget", move || {
                this.ask_forget(&key, &saved, &name);
            }));
        }
        if network.in_use {
            let (this, key, device) = (self.clone(), key.clone(), link.device.clone());
            buttons.push(ui::action("Disconnect", move || {
                this.disconnect(&key, &device);
            }));
        } else if network.saved.is_some() || network.security != Security::Unsupported {
            let (this, key) = (self.clone(), key.clone());
            let (device, network) = (link.device.clone(), network.clone());
            buttons.push(ui::action("Connect", move || {
                match (&network.saved, network.security) {
                    (Some(saved), _) => {
                        this.connect(&key, Some(saved), &device, &network.access_point);
                    }
                    (None, Security::Password(_)) => this.ask_password(&device, &network),
                    (None, _) => this.join(&device, &network, None),
                }
            }));
        }
        const BARS: [&str; 4] = ["\u{f091f}", "\u{f0922}", "\u{f0925}", "\u{f0928}"];
        self.networks.append(&row(
            view,
            BARS[usize::from(network.bars)],
            &network.name(),
            &note(view, &key, state),
            connected,
            &buttons,
        ));
        self.form.place(&key, &self.networks);
        if connected
            && !self.compact
            && let Some(details) = details(link)
        {
            self.networks.append(&details);
        }
    }

    pub(super) fn set_wifi(self: &Rc<Self>, on: bool) {
        let this = self.clone();
        let progress = if on {
            "Turning on…"
        } else {
            "Turning off…"
        };
        self.run("wifi", progress, async move |nm| {
            connect::set_wifi(&nm, on).await?;
            if on {
                this.scan();
            }
            Ok(())
        });
    }

    pub(super) fn scan(self: &Rc<Self>) {
        let this = self.clone();
        glib::spawn_future_local(async move {
            let Some(nm) = &this.nm else { return };
            let snapshot = nm::snapshot(nm).await;
            let Some(link) = snapshot.wifi.filter(|_| snapshot.wifi_enabled) else {
                return;
            };
            this.update(|view| view.scanning = true);
            connect::scan(nm, &link.device).await;
            glib::timeout_future(SCAN_TIME).await;
            this.update(|view| view.scanning = false);
        });
    }

    /// Connects to a network for the first time.
    fn join(self: &Rc<Self>, device: &str, network: &WifiNetwork, password: Option<String>) {
        self.form.close();
        let (device, network) = (device.to_owned(), network.clone());
        self.run(&network_key(&network), "Connecting…", async move |nm| {
            connect::join(&nm, &device, &network, password.as_deref()).await
        });
    }

    fn ask_password(self: &Rc<Self>, device: &str, network: &WifiNetwork) {
        let entry = ui::password();
        entry.set_show_peek_icon(true);
        let form = ui::ask(
            &entry,
            "Connect",
            {
                let this = self.clone();
                move || this.close_form()
            },
            {
                let (this, device, network) = (self.clone(), device.to_owned(), network.clone());
                move |password| {
                    // WPA needs at least 8 characters.
                    if password.len() < 8 {
                        let note = "The password has at least 8 characters".to_owned();
                        this.update(|view| {
                            view.notes.insert(network_key(&network), note);
                        });
                        return;
                    }
                    this.join(&device, &network, Some(password.to_owned()));
                }
            },
        );
        self.form.open(&network_key(network), &form);
        self.render();
        entry.grab_focus();
    }

    fn ask_forget(self: &Rc<Self>, key: &str, connection: &str, name: &str) {
        let form = ui::confirm(
            &format!("Forget {name}? You will need its password to connect again."),
            "Forget",
            {
                let this = self.clone();
                move || this.close_form()
            },
            {
                let (this, key) = (self.clone(), key.to_owned());
                let connection = connection.to_owned();
                move || {
                    let connection = connection.clone();
                    this.form.close();
                    this.run(&key, "Forgetting…", async move |nm| {
                        connect::forget(&nm, &connection).await
                    });
                }
            },
        );
        self.form.open(key, &form);
        self.render();
    }
}

/// The signal changes all the time, and a redraw between press and release
/// would swallow the click. So it follows only while scanning.
pub(super) fn keep_signal(old: &[WifiNetwork], new: &mut [WifiNetwork]) {
    for network in new {
        if let Some(old) = old.iter().find(|old| old.ssid == network.ssid) {
            network.bars = old.bars;
        }
    }
}

fn network_key(network: &WifiNetwork) -> String {
    format!("ssid {:?}", network.ssid)
}
