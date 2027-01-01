//! Bluetooth card: power switch, paired devices, scanning and pairing.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib::variant::{ObjectPath, ToVariant, Variant};
use gtk::prelude::{
    AccessibleExtManual, BoxExt, Cast, EditableExt, EntryExt, ObjectExt, WidgetExt,
};
use gtk::{gio, glib};

use crate::bluez::{self, ADAPTER, DEVICE, Device, Snapshot};
use crate::bus::{Service, message};
use crate::coalesce::Coalesce;
use crate::editor::{self, Editor};
use kit::ui;

const AGENT_PATH: &str = "/local/dotfiles/QuickPanel/Agent";
const AGENT_MANAGER: &str = "org.bluez.AgentManager1";
const REJECTED: &str = "org.bluez.Error.Rejected";
const SCAN_TIME: Duration = Duration::from_secs(15);
const RETRY_DELAY: Duration = Duration::from_secs(2);
const PAIR_TIMEOUT_MS: i32 = 90_000;

const AGENT_XML: &str = "<node><interface name='org.bluez.Agent1'>
<method name='Release'/>
<method name='RequestPinCode'><arg type='o' direction='in'/><arg type='s' direction='out'/></method>
<method name='DisplayPinCode'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>
<method name='RequestPasskey'><arg type='o' direction='in'/><arg type='u' direction='out'/></method>
<method name='DisplayPasskey'><arg type='o' direction='in'/><arg type='u' direction='in'/><arg type='q' direction='in'/></method>
<method name='RequestConfirmation'><arg type='o' direction='in'/><arg type='u' direction='in'/></method>
<method name='RequestAuthorization'><arg type='o' direction='in'/></method>
<method name='AuthorizeService'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>
<method name='Cancel'/>
</interface></node>";

/// What the device being paired needs from the user.
#[derive(Clone, PartialEq)]
enum Prompt {
    /// Type this code on the device.
    Show(String),
    /// Type the code that the device shows; true if only digits are allowed.
    Enter { digits: bool },
    /// Allow or reject, with the code to compare if there is one.
    Confirm(Option<String>),
}

#[derive(Clone)]
struct Pairing {
    path: String,
    keyboard: bool,
}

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
    editor: u32,
}

pub struct Bluetooth {
    pub root: gtk::Box,
    status: gtk::Label,
    switch: gtk::Switch,
    switch_handler: RefCell<Option<glib::SignalHandlerId>>,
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
    editor: Editor,
}

impl Bluetooth {
    pub fn new() -> Rc<Self> {
        let status = ui::wide_label("", &["dim"]);
        let title = ui::vbox(0);
        title.append(&ui::label("Bluetooth", &["title"]));
        title.append(&status);
        let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
        switch.update_property(&[gtk::accessible::Property::Label("Bluetooth")]);
        let icon = ui::label("\u{f294}", &["icon"]);
        let list = ui::vbox(2);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(460)
            .child(&list)
            .build();

        let root = ui::vbox(8);
        root.add_css_class("card");
        root.append(&ui::hbox(
            10,
            &[icon.upcast_ref(), title.upcast_ref(), switch.upcast_ref()],
        ));
        root.append(&scroll);

        let bus = Service::new(bluez::SERVICE);
        let bluetooth = Rc::new(Self {
            root,
            status,
            switch,
            switch_handler: RefCell::default(),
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
            editor: Editor::default(),
        });
        let handler = bluetooth.switch.connect_state_set({
            let bluetooth = bluetooth.clone();
            move |_, on| {
                bluetooth.set_power(on);
                glib::Propagation::Stop
            }
        });
        bluetooth.switch_handler.replace(Some(handler));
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

    // --- Rendering ---

    fn render(self: &Rc<Self>) {
        let mut view = self.view.borrow().clone();
        view.editor = self.editor.version();
        if self.shown.borrow().as_ref() == Some(&view) {
            return;
        }
        let this = self.clone();
        if self.editor.postpone(&self.list, move || this.render()) {
            return;
        }
        self.sync_switch(&view);
        let devices = &view.bluez.devices;
        let connected = devices.iter().filter(|d| d.connected).count();
        self.status.set_text(&match (&view.message, &view.bluez) {
            (Some(message), _) => message.clone(),
            (_, bluez) if !bluez.running => "Service not running".to_owned(),
            (_, bluez) if bluez.adapter.is_none() => "No adapter found".to_owned(),
            (_, bluez) if !bluez.powered => "Off".to_owned(),
            _ if connected > 0 => format!("{connected} connected"),
            _ => "On".to_owned(),
        });

        self.scroll.set_visible(view.bluez.powered);
        self.editor.keep_focus(&self.list, || {
            ui::clear(&self.list);
            if view.bluez.powered {
                self.render_devices(&view);
            }
        });
        self.shown.replace(Some(view));
    }

    fn sync_switch(&self, view: &View) {
        let handler = self.switch_handler.borrow();
        let handler = handler.as_ref().expect("connected in new()");
        self.switch.block_signal(handler);
        self.switch.set_active(view.bluez.powered);
        self.switch.set_state(view.bluez.powered);
        self.switch.unblock_signal(handler);
        self.switch.set_sensitive(view.bluez.adapter.is_some());
    }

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

    fn render_device(self: &Rc<Self>, view: &View, device: &Device) {
        let mut state = match view.notes.get(&device.path) {
            Some(note) => note.clone(),
            None if device.connected => "Connected".to_owned(),
            None if device.paired => "Not connected".to_owned(),
            None => "Ready to pair".to_owned(),
        };
        if let Some(battery) = device.battery {
            state += &format!(" · {battery}%");
        }
        let text = ui::vbox(0);
        text.append(&ui::wide_label(&device.name, &[]));
        text.append(&ui::wide_label(&state, &["dim", "state"]));

        let action = match (device.paired, device.connected) {
            (_, true) => "Disconnect",
            (true, false) => "Connect",
            (false, false) => "Pair",
        };
        let button = ui::action(action, {
            let (this, device) = (self.clone(), device.clone());
            move || {
                if device.paired || device.connected {
                    this.toggle(device.clone());
                } else {
                    this.pair(device.clone());
                }
            }
        });
        button.set_sensitive(view.busy.is_none());
        let name = format!("{action} {}", device.name);
        button.update_property(&[gtk::accessible::Property::Label(&name)]);

        let icon = ui::label(device_icon(&device.icon), &["icon"]);
        let row = ui::hbox(
            10,
            &[icon.upcast_ref(), text.upcast_ref(), button.upcast_ref()],
        );
        if device.paired {
            let more = ui::action("\u{f01d9}", {
                let (this, device) = (self.clone(), device.clone());
                move || this.toggle_menu(&device)
            });
            more.set_tooltip_text(Some("Rename or forget"));
            let name = format!("Rename or forget {}", device.name);
            more.update_property(&[gtk::accessible::Property::Label(&name)]);
            more.set_sensitive(view.busy.is_none());
            row.append(&more);
        }
        row.add_css_class("device");
        ui::set_class(&row, "connected", device.connected);
        self.list.append(&row);
        self.editor.place(&device.path, &self.list);
        if let Some(prompt) = &view.prompt
            && view.busy.as_ref() == Some(&device.path)
        {
            self.render_prompt(prompt);
        }
    }

    fn render_prompt(self: &Rc<Self>, prompt: &Prompt) {
        match prompt {
            Prompt::Show(code) => {
                self.list.append(&ui::label(
                    "Type this on the device, then press Enter:",
                    &["dim"],
                ));
                self.list.append(&ui::label(code, &["code"]));
            }
            Prompt::Enter { digits } => {
                self.list
                    .append(&ui::label("Enter the code of the device:", &["dim"]));
                let entry = gtk::Entry::builder().max_length(16).hexpand(true).build();
                if *digits {
                    entry.set_max_length(6);
                    entry.set_input_purpose(gtk::InputPurpose::Digits);
                }
                let submit = {
                    let (this, entry, digits) = (self.clone(), entry.clone(), *digits);
                    move || {
                        let text = entry.text();
                        let reply = if digits {
                            text.parse::<u32>().ok().map(|code| (code,).to_variant())
                        } else {
                            (!text.is_empty()).then(|| (text.as_str(),).to_variant())
                        };
                        // Leave the prompt open until the code is usable.
                        if reply.is_some() {
                            this.answer(Some(reply));
                        }
                    }
                };
                entry.connect_activate({
                    let submit = submit.clone();
                    move |_| submit()
                });
                let pair = ui::action("Pair", submit);
                self.list
                    .append(&ui::hbox(8, &[entry.upcast_ref(), pair.upcast_ref()]));
                entry.grab_focus();
            }
            Prompt::Confirm(code) => {
                let text = match code {
                    Some(_) => "Does the device show this code?",
                    None => "Pair with this device?",
                };
                self.list.append(&ui::label(text, &["dim"]));
                if let Some(code) = code {
                    self.list.append(&ui::label(code, &["code"]));
                }
                let (yes, no) = (self.clone(), self.clone());
                let reject = ui::action("Reject", move || no.answer(None));
                let allow = ui::action("Allow", move || yes.answer(Some(None)));
                self.list
                    .append(&ui::hbox(8, &[reject.upcast_ref(), allow.upcast_ref()]));
            }
        }
    }

    // --- Rename and forget ---

    fn close_editor(self: &Rc<Self>) {
        self.editor.close();
        self.render();
    }

    fn toggle_menu(self: &Rc<Self>, device: &Device) {
        if self.editor.is_open(&device.path) {
            self.close_editor();
            return;
        }
        let rename = ui::action("Rename", {
            let (this, device) = (self.clone(), device.clone());
            move || this.ask_name(&device)
        });
        let forget = ui::action("Forget", {
            let (this, device) = (self.clone(), device.clone());
            move || this.ask_forget(&device)
        });
        let form = editor::form();
        form.append(&editor::buttons(&[&rename, &forget]));
        self.editor.open(&device.path, &form);
        self.render();
    }

    fn ask_name(self: &Rc<Self>, device: &Device) {
        let entry = gtk::Entry::builder()
            .text(&device.name)
            .placeholder_text("Empty: the original name")
            .build();
        let (this, path) = (self.clone(), device.path.clone());
        let cancel = self.clone();
        let form = editor::ask(
            &entry,
            "Rename",
            move || cancel.close_editor(),
            move |name| {
                let (path, name) = (path.clone(), name.trim().to_owned());
                this.editor.close();
                this.with_adapter(move |this, bus, _| async move {
                    this.start(&path, "Renaming…");
                    let result = bus.set(&path, DEVICE, "Alias", name).await;
                    this.finish(&path, result.err().map(|error| message(&error)));
                });
            },
        );
        self.editor.open(&device.path, &form);
        self.render();
        entry.grab_focus();
    }

    fn ask_forget(self: &Rc<Self>, device: &Device) {
        let (this, path) = (self.clone(), device.path.clone());
        let cancel = self.clone();
        let form = editor::confirm(
            &format!(
                "Forget {}? You will have to pair it again to use it.",
                device.name
            ),
            "Forget",
            move || cancel.close_editor(),
            move || {
                let path = path.clone();
                this.editor.close();
                this.with_adapter(move |this, bus, adapter| async move {
                    this.start(&path, "Forgetting…");
                    let object = ObjectPath::try_from(path.as_str()).expect("path from BlueZ");
                    let args = Some((object,).to_variant());
                    let result = bus
                        .call(&adapter, ADAPTER, "RemoveDevice", args, 10_000)
                        .await;
                    this.finish(&path, result.err().map(|error| message(&error)));
                });
            },
        );
        self.editor.open(&device.path, &form);
        self.render();
    }

    // --- Actions ---

    fn set_power(self: &Rc<Self>, on: bool) {
        self.with_adapter(move |this, bus, adapter| async move {
            let result = bus.set(&adapter, ADAPTER, "Powered", on).await;
            this.update(|view| {
                view.message = result.err().map(|error| message(&error));
            });
            this.sync_switch(&this.view.borrow());
            let powered = on && this.view.borrow().message.is_none();
            if powered {
                this.reconnect(&bus).await;
            }
            this.refresh();
        });
    }

    /// Connects every paired device, all at once so that an absent one does
    /// not hold up the others.
    async fn reconnect(self: &Rc<Self>, bus: &Service) {
        let snapshot = bluez::snapshot(bus).await;
        let devices = snapshot.devices.iter();
        for device in devices.filter(|d| d.paired && !d.connected) {
            let (this, bus, path) = (self.clone(), bus.clone(), device.path.clone());
            glib::spawn_future_local(async move {
                this.update(|view| {
                    view.notes.insert(path.clone(), "Connecting…".to_owned());
                });
                let connect = || bus.call(&path, DEVICE, "Connect", None, 30_000);
                if connect().await.is_err() {
                    // The adapter may still be busy with another device.
                    glib::timeout_future(RETRY_DELAY).await;
                    let powered = this.view.borrow().bluez.powered;
                    if powered {
                        let _ = connect().await;
                    }
                }
                // A device that is off or away is simply "Not connected".
                this.update(|view| {
                    view.notes.remove(&path);
                });
                this.refresh();
            });
        }
    }

    fn toggle(self: &Rc<Self>, device: Device) {
        self.with_adapter(move |this, bus, _| async move {
            let (method, note, failed) = if device.connected {
                ("Disconnect", "Disconnecting…", "Could not disconnect")
            } else {
                ("Connect", "Connecting…", "Could not connect")
            };
            this.start(&device.path, note);
            let result = bus.call(&device.path, DEVICE, method, None, 30_000).await;
            this.finish(&device.path, result.err().map(|_| failed.to_owned()));
        });
    }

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

    /// BlueZ also stops the scan by itself when the panel closes.
    fn scan(self: &Rc<Self>) {
        self.with_adapter(|this, bus, adapter| async move {
            let result = bus
                .call(&adapter, ADAPTER, "StartDiscovery", None, 10_000)
                .await;
            let error = result.err().map(|error| message(&error));
            let started = error.is_none();
            this.update(|view| {
                view.message = error;
                view.scanning = started;
                view.show_nearby |= started;
            });
            if started {
                glib::timeout_future(SCAN_TIME).await;
                this.stop_scan(&bus, &adapter).await;
            }
        });
    }

    async fn stop_scan(self: &Rc<Self>, bus: &Service, adapter: &str) {
        if self.view.borrow().scanning {
            self.update(|view| view.scanning = false);
            let _ = bus
                .call(adapter, ADAPTER, "StopDiscovery", None, 10_000)
                .await;
        }
    }

    // --- Pairing ---

    fn pair(self: &Rc<Self>, device: Device) {
        self.with_adapter(move |this, bus, adapter| async move {
            this.start(&device.path, "Pairing…");
            this.pairing.replace(Some(Pairing {
                path: device.path.clone(),
                keyboard: device.icon == "input-keyboard",
            }));
            this.stop_scan(&bus, &adapter).await;
            let result = this.run_pairing(&bus, &device.path).await;
            this.pairing.replace(None);
            this.question.replace(None);
            this.finish(&device.path, result.err().map(|error| message(&error)));
        });
    }

    async fn run_pairing(self: &Rc<Self>, bus: &Service, path: &str) -> Result<(), glib::Error> {
        self.export_agent(bus)?;
        let agent = ObjectPath::try_from(AGENT_PATH).expect("valid object path");
        let args = (&agent, "KeyboardDisplay").to_variant();
        let manager = "/org/bluez";
        bus.call(manager, AGENT_MANAGER, "RegisterAgent", Some(args), 10_000)
            .await?;
        let paired = bus.call(path, DEVICE, "Pair", None, PAIR_TIMEOUT_MS).await;
        let args = (agent,).to_variant();
        let _ = bus
            .call(
                manager,
                AGENT_MANAGER,
                "UnregisterAgent",
                Some(args),
                10_000,
            )
            .await;
        paired?;
        // Trusted devices may reconnect on their own.
        bus.set(path, DEVICE, "Trusted", true).await?;
        self.update(|view| {
            view.prompt = None;
            view.notes.insert(path.to_owned(), "Connecting…".to_owned());
        });
        // Not every device has something to connect to; pairing still worked.
        let _ = bus.call(path, DEVICE, "Connect", None, 30_000).await;
        Ok(())
    }

    fn export_agent(self: &Rc<Self>, bus: &Service) -> Result<(), glib::Error> {
        if self.agent_ready.get() {
            return Ok(());
        }
        let node = gio::DBusNodeInfo::for_xml(AGENT_XML)?;
        let interface = node
            .lookup_interface("org.bluez.Agent1")
            .expect("defined in AGENT_XML");
        let this = self.clone();
        bus.bus
            .register_object(AGENT_PATH, &interface)
            .method_call(move |_, _, _, _, method, args, invocation| {
                this.on_agent_call(method, &args, invocation);
            })
            .build()?;
        self.agent_ready.set(true);
        Ok(())
    }

    fn on_agent_call(
        self: &Rc<Self>,
        method: &str,
        args: &Variant,
        invocation: gio::DBusMethodInvocation,
    ) {
        if matches!(method, "Release" | "Cancel") {
            self.question.replace(None);
            self.update(|view| view.prompt = None);
            invocation.return_value(None);
            return;
        }
        let device = args.try_child_value(0).and_then(|v| v.get::<ObjectPath>());
        let pairing = self.pairing.borrow().clone();
        let Some(pairing) = pairing.filter(|p| device.is_some_and(|d| d.as_str() == p.path)) else {
            invocation.return_dbus_error(REJECTED, "Unexpected Bluetooth device");
            return;
        };
        let code = args.try_child_value(1);
        let passkey = || {
            code.as_ref()
                .and_then(Variant::get::<u32>)
                .map(|c| format!("{c:06}"))
        };
        match method {
            // Old keyboards: we choose the PIN and the user types it there.
            "RequestPinCode" if pairing.keyboard => {
                let pin = format!("{:06}", glib::random_int_range(0, 1_000_000));
                invocation.return_value(Some(&(pin.as_str(),).to_variant()));
                self.update(|view| view.prompt = Some(Prompt::Show(pin)));
            }
            "RequestPinCode" => self.ask(Prompt::Enter { digits: false }, invocation),
            "RequestPasskey" => self.ask(Prompt::Enter { digits: true }, invocation),
            "RequestConfirmation" => self.ask(Prompt::Confirm(passkey()), invocation),
            "RequestAuthorization" => self.ask(Prompt::Confirm(None), invocation),
            "DisplayPinCode" | "DisplayPasskey" => {
                let pin = code.as_ref().and_then(Variant::get::<String>);
                let prompt = pin.or_else(passkey).map(Prompt::Show);
                self.update(|view| view.prompt = prompt);
                invocation.return_value(None);
            }
            "AuthorizeService" => invocation.return_value(None),
            _ => invocation.return_dbus_error(REJECTED, "Unsupported pairing request"),
        }
    }

    fn ask(self: &Rc<Self>, prompt: Prompt, invocation: gio::DBusMethodInvocation) {
        self.question.replace(Some(invocation));
        self.update(|view| view.prompt = Some(prompt));
    }

    /// Answers the open question: `None` rejects, `Some(value)` accepts.
    fn answer(self: &Rc<Self>, reply: Option<Option<Variant>>) {
        if let Some(invocation) = self.question.take() {
            match reply {
                Some(value) => invocation.return_value(value.as_ref()),
                None => invocation.return_dbus_error(REJECTED, "Pairing canceled"),
            }
        }
        self.update(|view| view.prompt = None);
    }
}

fn device_icon(name: &str) -> &'static str {
    match name {
        "input-keyboard" => "\u{f030c}",
        "input-mouse" => "\u{f037d}",
        "input-gaming" => "\u{f0297}",
        "phone" => "\u{f011c}",
        "computer" => "\u{f0322}",
        _ if name.starts_with("audio") => "\u{f02cb}",
        _ => "\u{f294}",
    }
}
