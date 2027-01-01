//! Network cards: cable, Wi-Fi and saved VPNs.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib::variant::{ObjectPath, ToVariant};
use gtk::prelude::{
    AccessibleExtManual, BoxExt, ButtonExt, Cast, EditableExt, ObjectExt, WidgetExt,
};
use gtk::{gio, glib};

use crate::bus::{Properties, Service, message};
use crate::coalesce::Coalesce;
use crate::editor::{self, Editor};
use crate::nm::{self, IpForm, Link, Network, Security, Snapshot, State, Vpn};
use crate::picker::{Choice, Picker};
use kit::ui;

const SCAN_TIME: Duration = Duration::from_secs(6);
const POLL: Duration = Duration::from_millis(250);
/// DHCP alone may take 45 seconds before NetworkManager gives up.
const CONNECT_POLLS: u32 = 60 * 4;
const FAILED: &str = "Could not connect";

/// Everything the cards show; they are rebuilt only when this changes.
#[derive(Clone, Default, PartialEq)]
struct View {
    nm: Snapshot,
    /// Text that replaces the state of a row, by device, network or VPN.
    notes: HashMap<String, String>,
    busy: bool,
    scanning: bool,
    editor: u32,
}

pub struct NetworkCards {
    pub root: gtk::Box,
    wired: gtk::Box,
    wifi: gtk::Box,
    wifi_status: gtk::Label,
    switch: gtk::Switch,
    switch_handler: RefCell<Option<glib::SignalHandlerId>>,
    networks: gtk::Box,
    scroll: gtk::ScrolledWindow,
    vpns: gtk::Box,
    /// The panel shows less than the settings window.
    compact: bool,
    nm: Option<Service>,
    subscriptions: RefCell<Vec<gio::SignalSubscription>>,
    updates: Rc<Coalesce>,
    view: RefCell<View>,
    shown: RefCell<Option<View>>,
    editor: Editor,
    /// While new settings are tried, the old ones exist only in memory.
    applying: Cell<bool>,
}

impl NetworkCards {
    pub fn new(compact: bool) -> Rc<Self> {
        let wifi_status = ui::wide_label("", &["dim"]);
        let title = ui::vbox(0);
        title.append(&ui::label("Wi-Fi", &["title"]));
        title.append(&wifi_status);
        let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
        switch.update_property(&[gtk::accessible::Property::Label("Wi-Fi")]);
        let icon = ui::label("\u{f05a9}", &["icon"]);
        let networks = ui::vbox(2);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(if compact { 210 } else { 480 })
            .child(&networks)
            .build();
        let wifi = ui::card(&[
            ui::hbox(
                10,
                &[icon.upcast_ref(), title.upcast_ref(), switch.upcast_ref()],
            )
            .upcast_ref(),
            scroll.upcast_ref(),
        ]);
        let wired = ui::card(&[]);
        let vpns = ui::card(&[]);
        let root = ui::vbox(10);
        for card in [&wired, &wifi, &vpns] {
            card.set_visible(false);
            root.append(card);
        }

        let cards = Rc::new(Self {
            root,
            wired,
            wifi,
            wifi_status,
            switch,
            switch_handler: RefCell::default(),
            networks,
            scroll,
            vpns,
            compact,
            nm: Service::new(nm::SERVICE),
            subscriptions: RefCell::default(),
            updates: Rc::default(),
            view: RefCell::default(),
            shown: RefCell::default(),
            editor: Editor::default(),
            applying: Cell::default(),
        });
        let handler = cards.switch.connect_state_set({
            let cards = cards.clone();
            move |_, on| {
                cards.set_wifi(on);
                glib::Propagation::Stop
            }
        });
        cards.switch_handler.replace(Some(handler));
        if let Some(nm) = &cards.nm {
            let watcher = cards.clone();
            cards
                .subscriptions
                .replace(nm.watch(move || watcher.refresh()));
        }
        cards.refresh();
        cards.scan();
        cards
    }

    /// Closing now would lose the settings to go back to.
    pub fn is_applying(&self) -> bool {
        self.applying.get()
    }

    fn refresh(self: &Rc<Self>) {
        let this = self.clone();
        self.updates.trigger(async move || {
            if let Some(nm) = &this.nm {
                let snapshot = nm::snapshot(nm).await;
                this.update(|view| {
                    let old = std::mem::replace(&mut view.nm, snapshot);
                    if !view.scanning {
                        keep_signal(&old.networks, &mut view.nm.networks);
                    }
                });
            } else {
                this.render();
            }
        });
    }

    fn update(self: &Rc<Self>, change: impl FnOnce(&mut View)) {
        change(&mut self.view.borrow_mut());
        self.render();
    }

    // --- Rendering ---

    fn render(self: &Rc<Self>) {
        let mut view = self.view.borrow().clone();
        view.editor = self.editor.version();
        if self.shown.borrow().as_ref() == Some(&view) {
            return;
        }
        let this = self.clone();
        if self.editor.postpone(&self.root, move || this.render()) {
            return;
        }
        self.editor.keep_focus(&self.root, || {
            self.render_wired(&view);
            self.render_wifi(&view);
            self.render_vpns(&view);
        });
        self.shown.replace(Some(view));
    }

    fn render_wired(self: &Rc<Self>, view: &View) {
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
            self.row(
                &self.wired,
                view,
                "\u{f0200}",
                &name,
                &state,
                connected,
                &buttons,
            );
            self.editor.place(&link.device, &self.wired);
            if !self.compact && link.state == State::Connected {
                details(&self.wired, link);
            }
        }
    }

    fn render_wifi(self: &Rc<Self>, view: &View) {
        ui::clear(&self.networks);
        let Some(link) = &view.nm.wifi else {
            self.wifi.set_visible(false);
            return;
        };
        self.wifi.set_visible(true);
        let on = view.nm.wifi_enabled;
        let handler = self.switch_handler.borrow();
        let handler = handler.as_ref().expect("connected in new()");
        self.switch.block_signal(handler);
        self.switch.set_active(on);
        self.switch.set_state(on);
        self.switch.unblock_signal(handler);

        let in_use = view.nm.networks.iter().find(|network| network.in_use);
        let state = match (on, link.state, in_use) {
            (false, _, _) => "Off".to_owned(),
            (_, State::Connected, Some(network)) => network.name(),
            (_, State::Connected, None) => "Connected".to_owned(),
            (_, State::Connecting, _) => "Connecting…".to_owned(),
            _ => "Not connected".to_owned(),
        };
        self.wifi_status.set_text(&note(view, "wifi", &state));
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

    fn render_network(self: &Rc<Self>, view: &View, link: &Link, network: &Network) {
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
        self.row(
            &self.networks,
            view,
            BARS[usize::from(network.bars)],
            &network.name(),
            &note(view, &key, state),
            connected,
            &buttons,
        );
        self.editor.place(&key, &self.networks);
        if connected && !self.compact {
            details(&self.networks, link);
        }
    }

    fn render_vpns(self: &Rc<Self>, view: &View) {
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
            self.row(
                &self.vpns,
                view,
                "\u{f0582}",
                &vpn.name,
                &note(view, &vpn.connection, state),
                vpn.state == State::Connected,
                &[button],
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        list: &gtk::Box,
        view: &View,
        icon: &str,
        name: &str,
        state: &str,
        connected: bool,
        buttons: &[gtk::Button],
    ) {
        let text = ui::vbox(0);
        text.append(&ui::wide_label(name, &[]));
        text.append(&ui::wide_label(state, &["dim", "state"]));
        let row = ui::hbox(
            10,
            &[ui::label(icon, &["icon"]).upcast_ref(), text.upcast_ref()],
        );
        for button in buttons {
            let action = button.label().unwrap_or_default();
            let label = format!("{action} {name}");
            button.update_property(&[gtk::accessible::Property::Label(&label)]);
            button.set_sensitive(!view.busy);
            row.append(button);
        }
        row.add_css_class("device");
        ui::set_class(&row, "connected", connected);
        list.append(&row);
    }

    // --- Forms ---

    fn close_editor(self: &Rc<Self>) {
        self.editor.close();
        self.render();
    }

    fn ask_password(self: &Rc<Self>, device: &str, network: &Network) {
        let entry = gtk::PasswordEntry::builder()
            .show_peek_icon(true)
            .placeholder_text("Password")
            .build();
        let form = editor::ask(
            &entry,
            "Connect",
            {
                let this = self.clone();
                move || this.close_editor()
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
        self.editor.open(&network_key(network), &form);
        self.render();
        entry.grab_focus();
    }

    fn ask_forget(self: &Rc<Self>, key: &str, connection: &str, name: &str) {
        let form = editor::confirm(
            &format!("Forget {name}? You will need its password to connect again."),
            "Forget",
            {
                let this = self.clone();
                move || this.close_editor()
            },
            {
                let (this, key) = (self.clone(), key.to_owned());
                let connection = connection.to_owned();
                move || {
                    let connection = connection.clone();
                    this.editor.close();
                    this.run(&key, "Forgetting…", async move |nm| {
                        nm.call(&connection, nm::CONNECTION, "Delete", None, 10_000)
                            .await
                            .map(drop)
                            .map_err(|error| message(&error))
                    });
                }
            },
        );
        self.editor.open(key, &form);
        self.render();
    }

    fn edit_button(self: &Rc<Self>, key: &str, link: &Link) -> gtk::Button {
        let (this, key, link) = (self.clone(), key.to_owned(), link.clone());
        ui::action("Edit IP", move || {
            if this.editor.is_open(&key) {
                this.close_editor();
                return;
            }
            let (this, key, link) = (this.clone(), key.clone(), link.clone());
            glib::spawn_future_local(async move {
                let (Some(nm), Some(connection)) = (this.nm.clone(), link.connection.clone())
                else {
                    return;
                };
                if let Ok(settings) = nm::settings(&nm, &connection).await {
                    let values = IpForm::read(&settings, link.ip.as_ref());
                    let form = this.ip_form(&key, &link, values);
                    this.editor.open(&key, &form);
                    this.render();
                }
            });
        })
    }

    fn ip_form(self: &Rc<Self>, key: &str, link: &Link, values: IpForm) -> gtk::Box {
        let form = editor::form();
        let field = |name: &str, value: &str, hint: &str| {
            let entry = gtk::Entry::builder()
                .text(value)
                .placeholder_text(hint)
                .hexpand(true)
                .build();
            entry.update_property(&[gtk::accessible::Property::Label(name)]);
            let title = ui::label(name, &["dim"]);
            title.set_width_chars(9);
            let row = ui::hbox(8, &[title.upcast_ref(), entry.upcast_ref()]);
            (row, entry)
        };
        let (address_row, address) = field("Address", &values.address, "192.168.1.10/24");
        let (gateway_row, gateway) = field("Gateway", &values.gateway, "192.168.1.1");
        let (dns_row, dns) = field("DNS", &values.dns, "Automatic");
        let manual = Rc::new(Cell::new(values.manual));
        let show = {
            let (address_row, gateway_row) = (address_row.clone(), gateway_row.clone());
            move |manual: bool| {
                address_row.set_visible(manual);
                gateway_row.set_visible(manual);
            }
        };
        show(values.manual);
        let method = Picker::new("Address type", {
            let manual = manual.clone();
            move |id| {
                manual.set(id == "manual");
                show(manual.get());
            }
        });
        let choice = |id: &str, label: &str| Choice {
            id: id.to_owned(),
            label: label.to_owned(),
        };
        method.show(
            &[
                choice("auto", "Automatic (DHCP)"),
                choice("manual", "Fixed address"),
            ],
            if values.manual { "manual" } else { "auto" },
        );
        let error = ui::label("", &["error"]);
        error.set_wrap(true);
        error.set_visible(false);

        let apply = ui::action("Apply", {
            let (this, key, link) = (self.clone(), key.to_owned(), link.clone());
            let (address, gateway, dns) = (address.clone(), gateway.clone(), dns.clone());
            let error = error.clone();
            // The closure keeps the drop-down's logic alive as long as the form.
            let _method = method.clone();
            move || {
                let _ = &_method;
                let values = IpForm {
                    manual: manual.get(),
                    address: address.text().into(),
                    gateway: gateway.text().into(),
                    dns: dns.text().into(),
                };
                match values.apply(&nm::Settings::new()) {
                    Ok(_) => this.apply_ip(&key, &link, values),
                    Err(text) => {
                        error.set_text(&text);
                        error.set_visible(true);
                    }
                }
            }
        });
        let cancel = {
            let this = self.clone();
            ui::action("Cancel", move || this.close_editor())
        };
        form.append(&method.root);
        for row in [&address_row, &gateway_row, &dns_row] {
            form.append(row);
        }
        form.append(&error);
        form.append(&editor::buttons(&[&cancel, &apply]));
        form
    }

    // --- Actions ---

    /// Runs one action at a time and shows its progress in the row `key`.
    fn run<F>(self: &Rc<Self>, key: &str, progress: &str, action: F)
    where
        F: AsyncFnOnce(Service) -> Result<(), String> + 'static,
    {
        let Some(nm) = self.nm.clone().filter(|_| !self.view.borrow().busy) else {
            return;
        };
        let (this, key) = (self.clone(), key.to_owned());
        self.update(|view| {
            view.busy = true;
            view.notes.insert(key.clone(), progress.to_owned());
        });
        glib::spawn_future_local(async move {
            let result = action(nm).await;
            this.update(|view| {
                view.busy = false;
                view.notes.remove(&key);
                if let Err(error) = result {
                    view.notes.insert(key, error);
                }
            });
            this.refresh();
        });
    }

    fn set_wifi(self: &Rc<Self>, on: bool) {
        let this = self.clone();
        let progress = if on {
            "Turning on…"
        } else {
            "Turning off…"
        };
        self.run("wifi", progress, async move |nm| {
            nm.set(nm::ROOT, nm::MANAGER, "WirelessEnabled", on)
                .await
                .map_err(|error| message(&error))?;
            if on {
                this.scan();
            }
            Ok(())
        });
    }

    fn scan(self: &Rc<Self>) {
        let this = self.clone();
        glib::spawn_future_local(async move {
            let Some(nm) = &this.nm else { return };
            let snapshot = nm::snapshot(nm).await;
            let Some(link) = snapshot.wifi.filter(|_| snapshot.wifi_enabled) else {
                return;
            };
            this.update(|view| view.scanning = true);
            let options = (Properties::new(),).to_variant();
            // It refuses when the last scan was a moment ago; that is fine.
            let _ = nm
                .call(
                    &link.device,
                    nm::WIRELESS,
                    "RequestScan",
                    Some(options),
                    10_000,
                )
                .await;
            glib::timeout_future(SCAN_TIME).await;
            this.update(|view| view.scanning = false);
        });
    }

    fn connect(self: &Rc<Self>, key: &str, connection: Option<&str>, device: &str, target: &str) {
        let connection = connection.map(str::to_owned);
        let (device, target) = (device.to_owned(), target.to_owned());
        self.run(key, "Connecting…", async move |nm| match connection {
            Some(connection) => activate(&nm, &connection, &device, &target).await,
            None => add(&nm, nm::Settings::new(), &device, &target)
                .await
                .map(drop),
        });
    }

    /// Connects to a network for the first time.
    fn join(self: &Rc<Self>, device: &str, network: &Network, password: Option<String>) {
        self.editor.close();
        let (device, network) = (device.to_owned(), network.clone());
        self.run(&network_key(&network), "Connecting…", async move |nm| {
            let settings = nm::new_wifi(&network, password.as_deref());
            let added = add(&nm, settings, &device, &network.access_point).await;
            added.map_err(|error| match password {
                Some(_) if error == FAILED => "Could not connect. Is the password right?".into(),
                _ => error,
            })
        });
    }

    fn disconnect(self: &Rc<Self>, key: &str, device: &str) {
        let device = device.to_owned();
        self.run(key, "Disconnecting…", async move |nm| {
            nm.call(&device, nm::DEVICE, "Disconnect", None, 30_000)
                .await
                .map(drop)
                .map_err(|error| message(&error))
        });
    }

    fn toggle_vpn(self: &Rc<Self>, vpn: &Vpn) {
        let vpn = vpn.clone();
        let progress = if vpn.active.is_some() {
            "Disconnecting…"
        } else {
            "Connecting…"
        };
        self.run(&vpn.connection.clone(), progress, async move |nm| {
            let Some(active) = &vpn.active else {
                return activate(&nm, &vpn.connection, "/", "/").await;
            };
            let args = (object(active),).to_variant();
            nm.call(
                nm::ROOT,
                nm::MANAGER,
                "DeactivateConnection",
                Some(args),
                30_000,
            )
            .await
            .map(drop)
            .map_err(|error| message(&error))
        });
    }

    /// Saves new IP settings and reconnects; if that fails, goes back.
    fn apply_ip(self: &Rc<Self>, key: &str, link: &Link, values: IpForm) {
        let Some(connection) = link.connection.clone() else {
            return;
        };
        if self.view.borrow().busy {
            return;
        }
        self.editor.close();
        self.applying.set(true);
        let (this, link) = (self.clone(), link.clone());
        self.run(key, "Applying…", async move |nm| {
            let result = async {
                let old = nm::settings(&nm, &connection)
                    .await
                    .map_err(|error| message(&error))?;
                let new = values.apply(&old)?;
                save(&nm, &connection, new).await?;
                if link.state != State::Connected {
                    return Ok(());
                }
                if activate(&nm, &connection, &link.device, "/").await.is_ok() {
                    return Ok(());
                }
                save(&nm, &connection, old).await?;
                match activate(&nm, &connection, &link.device, "/").await {
                    Ok(()) => Err("Failed, old settings are back".to_owned()),
                    Err(_) => Err("Old settings restored, not connected".to_owned()),
                }
            }
            .await;
            this.applying.set(false);
            result
        });
    }
}

/// The signal changes all the time, and a redraw between press and release
/// would swallow the click. So it follows only while scanning.
fn keep_signal(old: &[Network], new: &mut [Network]) {
    for network in new {
        if let Some(old) = old.iter().find(|old| old.ssid == network.ssid) {
            network.bars = old.bars;
        }
    }
}

fn note(view: &View, key: &str, state: &str) -> String {
    view.notes
        .get(key)
        .map_or_else(|| state.to_owned(), Clone::clone)
}

fn network_key(network: &Network) -> String {
    format!("ssid {:?}", network.ssid)
}

fn details(list: &gtk::Box, link: &Link) {
    let Some(ip) = &link.ip else { return };
    let speed = match link.speed {
        0 => String::new(),
        speed if speed >= 1000 && speed % 100 == 0 => format!("{} Gb/s", speed as f32 / 1000.0),
        speed => format!("{speed} Mb/s"),
    };
    let table = ui::vbox(4);
    table.add_css_class("details");
    for (name, value) in [
        ("Address", &ip.address),
        ("Gateway", &ip.gateway),
        ("DNS", &ip.dns.join(", ")),
        ("Speed", &speed),
    ] {
        if value.is_empty() {
            continue;
        }
        let title = ui::label(name, &["dim"]);
        title.set_width_chars(9);
        let value = ui::wide_label(value, &[]);
        value.set_selectable(true);
        table.append(&ui::hbox(8, &[title.upcast_ref(), value.upcast_ref()]));
    }
    list.append(&table);
}

fn object(path: &str) -> ObjectPath {
    ObjectPath::try_from(path).expect("paths come from D-Bus")
}

async fn save(nm: &Service, connection: &str, settings: nm::Settings) -> Result<(), String> {
    // 1: write to disk. Passwords that are left out stay as they are.
    let args = (settings, 1u32, Properties::new()).to_variant();
    nm.call(connection, nm::CONNECTION, "Update2", Some(args), 30_000)
        .await
        .map(drop)
        .map_err(|error| message(&error))
}

async fn activate(
    nm: &Service,
    connection: &str,
    device: &str,
    target: &str,
) -> Result<(), String> {
    let args = (object(connection), object(device), object(target)).to_variant();
    let reply = nm
        .call(
            nm::ROOT,
            nm::MANAGER,
            "ActivateConnection",
            Some(args),
            30_000,
        )
        .await
        .map_err(|error| message(&error))?;
    let active: Option<(ObjectPath,)> = reply.get();
    match active {
        Some((active,)) if connected(nm, active.as_str()).await => Ok(()),
        _ => Err(FAILED.to_owned()),
    }
}

/// Saves a new connection and uses it; removes it again if it does not work.
async fn add(
    nm: &Service,
    settings: nm::Settings,
    device: &str,
    target: &str,
) -> Result<(), String> {
    let args = (settings, object(device), object(target)).to_variant();
    let reply = nm
        .call(
            nm::ROOT,
            nm::MANAGER,
            "AddAndActivateConnection",
            Some(args),
            30_000,
        )
        .await
        .map_err(|error| message(&error))?;
    let Some((connection, active)) = reply.get::<(ObjectPath, ObjectPath)>() else {
        return Err(FAILED.to_owned());
    };
    if connected(nm, active.as_str()).await {
        return Ok(());
    }
    let _ = nm
        .call(connection.as_str(), nm::CONNECTION, "Delete", None, 10_000)
        .await;
    Err(FAILED.to_owned())
}

/// Waits until the connection works, fails or takes too long.
async fn connected(nm: &Service, active: &str) -> bool {
    for _ in 0..CONNECT_POLLS {
        let state = nm.get(active, nm::ACTIVE, "State").await;
        match state.and_then(|state| state.get::<u32>()) {
            Some(2) => return true,
            Some(0 | 1) => glib::timeout_future(POLL).await,
            // Failed connections are removed soon.
            _ => return false,
        }
    }
    false
}
