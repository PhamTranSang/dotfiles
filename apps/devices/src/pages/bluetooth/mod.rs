//! Bluetooth: a card with the power switch and the devices.

mod device;
mod pairing;
mod power;
mod scan;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gtk::prelude::{BoxExt, Cast, WidgetExt};
use gtk::{gio, glib};
use kit_ui::{self as ui, InlineForm, SwitchHeader};

use crate::models::bluetooth::{Pairing, Prompt, Snapshot};
use crate::services::bluez;
use crate::services::bus::Service;
use crate::services::coalesce::Coalesce;

/// Everything the card shows. It is rebuilt only when this changes, so that
/// signal strength updates cannot swallow a click.
#[derive(Clone, Default, PartialEq)]
struct View {
    bluez: Snapshot,
    /// Text that replaces a device's state, by path.
    notes: HashMap<String, String>,
    busy: Option<String>,
    prompt: Option<Prompt>,
    message: Option<String>,
    scanning: bool,
    /// Unpaired devices stay listed after a scan ends.
    show_nearby: bool,
    form: u32,
}

pub struct Bluetooth {
    pub root: gtk::Box,
    header: SwitchHeader,
    scroll: gtk::ScrolledWindow,
    list: gtk::Box,
    bus: Option<Service>,
    subscriptions: RefCell<Vec<gio::SignalSubscription>>,
    updates: Rc<Coalesce>,
    view: RefCell<View>,
    shown: RefCell<Option<View>>,
    pairing: RefCell<Option<Pairing>>,
    /// The agent call that the current prompt answers.
    question: RefCell<Option<gio::DBusMethodInvocation>>,
    agent_ready: Cell<bool>,
    form: InlineForm,
}

impl Bluetooth {
    pub fn new() -> Rc<Self> {
        let weak: Rc<RefCell<Weak<Self>>> = Rc::default();
        let header = SwitchHeader::new("\u{f294}", "Bluetooth", {
            let weak = weak.clone();
            move |on| {
                if let Some(bluetooth) = weak.borrow().upgrade() {
                    bluetooth.set_power(on);
                }
            }
        });
        let list = ui::vbox(2);
        let scroll = ui::scroll(&list);
        scroll.set_propagate_natural_height(true);
        scroll.set_max_content_height(460);

        let root = ui::card(&[header.root.upcast_ref(), scroll.upcast_ref()]);

        let bus = Service::new(bluez::SERVICE);
        let bluetooth = Rc::new(Self {
            root,
            header,
            scroll,
            list,
            bus,
            subscriptions: RefCell::default(),
            updates: Rc::default(),
            view: RefCell::default(),
            shown: RefCell::default(),
            pairing: RefCell::default(),
            question: RefCell::default(),
            agent_ready: Cell::default(),
            form: InlineForm::default(),
        });
        weak.replace(Rc::downgrade(&bluetooth));
        if let Some(bus) = &bluetooth.bus {
            let watcher = bluetooth.clone();
            let subscriptions = bus.watch(move || watcher.refresh());
            bluetooth.subscriptions.replace(subscriptions);
        }
        bluetooth.refresh();
        bluetooth
    }

    pub fn is_pairing(&self) -> bool {
        self.pairing.borrow().is_some()
    }

    /// Reads BlueZ again and shows the result.
    fn refresh(self: &Rc<Self>) {
        let this = self.clone();
        self.updates.trigger(async move || {
            if let Some(bus) = &this.bus {
                let snapshot = bluez::snapshot(bus).await;
                this.update(|view| view.bluez = snapshot);
            } else {
                this.render();
            }
        });
    }

    fn update(self: &Rc<Self>, change: impl FnOnce(&mut View)) {
        change(&mut self.view.borrow_mut());
        self.render();
    }

    /// Runs `action` with the bus and the adapter path, if there are any.
    fn with_adapter<F>(self: &Rc<Self>, action: impl FnOnce(Rc<Self>, Service, String) -> F)
    where
        F: Future<Output = ()> + 'static,
    {
        let adapter = self.view.borrow().bluez.adapter.clone();
        if let (Some(bus), Some(adapter)) = (self.bus.clone(), adapter) {
            glib::spawn_future_local(action(self.clone(), bus, adapter));
        }
    }

    fn render(self: &Rc<Self>) {
        let mut view = self.view.borrow().clone();
        view.form = self.form.version();
        if self.shown.borrow().as_ref() == Some(&view) {
            return;
        }
        let this = self.clone();
        if self.form.postpone(&self.list, move || this.render()) {
            return;
        }
        self.sync_switch(&view);
        let devices = &view.bluez.devices;
        let connected = devices.iter().filter(|d| d.connected).count();
        self.header.set_status(&match (&view.message, &view.bluez) {
            (Some(message), _) => message.clone(),
            (_, bluez) if !bluez.running => "Service not running".to_owned(),
            (_, bluez) if bluez.adapter.is_none() => "No adapter found".to_owned(),
            (_, bluez) if !bluez.powered => "Off".to_owned(),
            _ if connected > 0 => format!("{connected} connected"),
            _ => "On".to_owned(),
        });

        self.scroll.set_visible(view.bluez.powered);
        self.form.keep_focus(&self.list, || {
            ui::clear(&self.list);
            if view.bluez.powered {
                self.render_devices(&view);
            }
        });
        self.shown.replace(Some(view));
    }

    fn sync_switch(&self, view: &View) {
        self.header.show(view.bluez.powered);
        self.header.set_sensitive(view.bluez.adapter.is_some());
    }

    /// Shows a note for the device until `finish`.
    fn start(self: &Rc<Self>, path: &str, note: &str) {
        self.update(|view| {
            view.busy = Some(path.to_owned());
            view.notes.insert(path.to_owned(), note.to_owned());
        });
    }

    fn finish(self: &Rc<Self>, path: &str, error: Option<String>) {
        self.update(|view| {
            view.busy = None;
            view.prompt = None;
            view.notes.remove(path);
            if let Some(error) = error {
                view.notes.insert(path.to_owned(), error);
            }
        });
        self.refresh();
    }

    /// The devices, and the button to find new ones.
    fn render_devices(self: &Rc<Self>, view: &View) {
        let (paired, nearby): (Vec<_>, Vec<_>) = view.bluez.devices.iter().partition(|d| d.paired);
        for device in &paired {
            self.render_device(view, device);
        }
        if paired.is_empty() {
            self.list.append(&ui::label("No paired devices", &["dim"]));
        }
        if view.show_nearby {
            // Nameless devices are mostly beacons that nobody can identify.
            let nearby: Vec<_> = nearby.into_iter().filter(|d| d.named).collect();
            let empty = nearby.is_empty() && !view.scanning;
            let title = if empty {
                "No new devices found"
            } else {
                "Nearby"
            };
            self.list.append(&ui::label(title, &["dim"]));
            for device in nearby {
                self.render_device(view, device);
            }
        }
        let this = self.clone();
        let text = if view.scanning {
            "Scanning…"
        } else {
            "\u{f067}  Add device"
        };
        let scan = ui::action(text, move || this.scan());
        scan.set_sensitive(!view.scanning && view.busy.is_none());
        scan.set_margin_top(6);
        self.list.append(&scan);
    }
}
