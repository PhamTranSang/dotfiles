//! Network: a card each for cables, Wi-Fi and saved VPNs.

mod ip;
mod vpn;
mod wifi;
mod wired;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gtk::prelude::{BoxExt, ButtonExt, Cast, WidgetExt};
use gtk::{gio, glib};
use kit_ui::{self as ui, InlineForm, SwitchHeader};

use crate::models::network::{Link, Snapshot};
use crate::services::bus::Service;
use crate::services::coalesce::Coalesce;
use crate::services::nm::{self, connect};

/// Everything the cards show; they are rebuilt only when this changes.
#[derive(Clone, Default, PartialEq)]
struct View {
    nm: Snapshot,
    /// Text that replaces the state of a row, by device, network or VPN.
    notes: HashMap<String, String>,
    busy: bool,
    scanning: bool,
    form: u32,
}

pub struct Network {
    pub root: gtk::Box,
    wired: gtk::Box,
    wifi: gtk::Box,
    wifi_header: SwitchHeader,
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
    form: InlineForm,
    /// While new settings are tried, the old ones exist only in memory.
    applying: Cell<bool>,
}

impl Network {
    pub fn new(compact: bool) -> Rc<Self> {
        let weak: Rc<RefCell<Weak<Self>>> = Rc::default();
        let wifi_header = SwitchHeader::new("\u{f05a9}", "Wi-Fi", {
            let weak = weak.clone();
            move |on| {
                if let Some(network) = weak.borrow().upgrade() {
                    network.set_wifi(on);
                }
            }
        });
        let networks = ui::vbox(2);
        let scroll = ui::scroll(&networks);
        scroll.set_propagate_natural_height(true);
        scroll.set_max_content_height(if compact { 210 } else { 480 });
        let wifi = ui::card(&[wifi_header.root.upcast_ref(), scroll.upcast_ref()]);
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
            wifi_header,
            networks,
            scroll,
            vpns,
            compact,
            nm: Service::new(nm::SERVICE),
            subscriptions: RefCell::default(),
            updates: Rc::default(),
            view: RefCell::default(),
            shown: RefCell::default(),
            form: InlineForm::default(),
            applying: Cell::default(),
        });
        weak.replace(Rc::downgrade(&cards));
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
                        wifi::keep_signal(&old.networks, &mut view.nm.networks);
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

    fn render(self: &Rc<Self>) {
        let mut view = self.view.borrow().clone();
        view.form = self.form.version();
        if self.shown.borrow().as_ref() == Some(&view) {
            return;
        }
        let this = self.clone();
        if self.form.postpone(&self.root, move || this.render()) {
            return;
        }
        self.form.keep_focus(&self.root, || {
            self.render_wired(&view);
            self.render_wifi(&view);
            self.render_vpns(&view);
        });
        self.shown.replace(Some(view));
    }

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

    fn connect(self: &Rc<Self>, key: &str, connection: Option<&str>, device: &str, target: &str) {
        let connection = connection.map(str::to_owned);
        let (device, target) = (device.to_owned(), target.to_owned());
        self.run(key, "Connecting…", async move |nm| match connection {
            Some(connection) => connect::activate(&nm, &connection, &device, &target).await,
            None => connect::add(&nm, nm::Settings::new(), &device, &target).await,
        });
    }

    fn disconnect(self: &Rc<Self>, key: &str, device: &str) {
        let device = device.to_owned();
        self.run(key, "Disconnecting…", async move |nm| {
            connect::disconnect(&nm, &device).await
        });
    }

    fn close_form(self: &Rc<Self>) {
        self.form.close();
        self.render();
    }
}

/// A row of any card. Its buttons wait while something else is done.
fn row(
    view: &View,
    icon: &str,
    name: &str,
    state: &str,
    connected: bool,
    buttons: &[gtk::Button],
) -> gtk::Box {
    for button in buttons {
        let action = button.label().unwrap_or_default();
        ui::describe(button, &format!("{action} {name}"));
        button.set_sensitive(!view.busy);
    }
    ui::item_row(icon, name, state, connected, buttons)
}

/// What a row says: the state, unless there is news about it.
fn note(view: &View, key: &str, state: &str) -> String {
    view.notes
        .get(key)
        .map_or_else(|| state.to_owned(), Clone::clone)
}

/// Address and speed, below the row of what is connected.
fn details(link: &Link) -> Option<gtk::Box> {
    let ip = link.ip.as_ref()?;
    let speed = match link.speed {
        0 => String::new(),
        speed if speed >= 1000 && speed % 100 == 0 => format!("{} Gb/s", speed as f32 / 1000.0),
        speed => format!("{speed} Mb/s"),
    };
    Some(ui::details(&[
        ("Address", &ip.address),
        ("Gateway", &ip.gateway),
        ("DNS", &ip.dns.join(", ")),
        ("Speed", &speed),
    ]))
}
