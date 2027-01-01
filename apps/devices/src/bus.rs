//! D-Bus calls to one system service.

use std::collections::HashMap;

use gtk::glib::variant::{ObjectPath, ToVariant, Variant};
use gtk::{gio, glib};

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

pub type Properties = HashMap<String, Variant>;
pub type Interfaces = HashMap<String, Properties>;

#[derive(Clone)]
pub struct Service {
    pub bus: gio::DBusConnection,
    name: &'static str,
}

impl Service {
    pub fn new(name: &'static str) -> Option<Self> {
        let bus = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE)
            .inspect_err(|error| eprintln!("devices: {error}"))
            .ok()?;
        Some(Self { bus, name })
    }

    pub async fn call(
        &self,
        path: &str,
        interface: &str,
        method: &str,
        args: Option<Variant>,
        timeout_ms: i32,
    ) -> Result<Variant, glib::Error> {
        self.bus
            .call_future(
                Some(self.name),
                path,
                interface,
                method,
                args.as_ref(),
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                timeout_ms,
            )
            .await
    }

    pub async fn get(&self, path: &str, interface: &str, property: &str) -> Option<Variant> {
        let args = (interface, property).to_variant();
        let reply = self.call(path, PROPERTIES, "Get", Some(args), 10_000).await;
        reply.ok()?.try_child_value(0)?.as_variant()
    }

    pub async fn set(
        &self,
        path: &str,
        interface: &str,
        property: &str,
        value: impl ToVariant,
    ) -> Result<Variant, glib::Error> {
        let args = (interface, property, value.to_variant()).to_variant();
        self.call(path, PROPERTIES, "Set", Some(args), 10_000).await
    }

    /// Every object of the service, or `None` when it is not running.
    pub async fn objects(&self, root: &str) -> Option<HashMap<ObjectPath, Interfaces>> {
        let manager = "org.freedesktop.DBus.ObjectManager";
        let reply = self
            .call(root, manager, "GetManagedObjects", None, 5_000)
            .await;
        reply.ok()?.get().map(|(objects,)| objects)
    }

    /// Calls `changed` for every signal and when the service starts or stops,
    /// for as long as the returned subscriptions are kept.
    pub fn watch(&self, changed: impl Fn() + Clone + 'static) -> Vec<gio::SignalSubscription> {
        let subscribe = |sender, member, arg0| {
            let changed = changed.clone();
            self.bus.subscribe_to_signal(
                Some(sender),
                None,
                member,
                None,
                arg0,
                gio::DBusSignalFlags::NONE,
                move |_| changed(),
            )
        };
        vec![
            subscribe(self.name, None, None),
            subscribe(
                "org.freedesktop.DBus",
                Some("NameOwnerChanged"),
                Some(self.name),
            ),
        ]
    }
}

/// The text of a D-Bus error without its technical prefix.
pub fn message(error: &glib::Error) -> String {
    let mut error = error.clone();
    gio::DBusError::strip_remote_error(&mut error);
    error.message().to_owned()
}

pub fn flag(properties: &Properties, key: &str) -> bool {
    properties
        .get(key)
        .and_then(Variant::get::<bool>)
        .unwrap_or(false)
}

pub fn text(properties: &Properties, key: &str) -> Option<String> {
    properties
        .get(key)
        .and_then(Variant::get::<String>)
        .filter(|text| !text.is_empty())
}

pub fn number(properties: &Properties, key: &str) -> u32 {
    properties
        .get(key)
        .and_then(Variant::get::<u32>)
        .unwrap_or(0)
}

/// An object path; "/" means that there is none.
pub fn path(properties: &Properties, key: &str) -> Option<String> {
    properties
        .get(key)
        .and_then(Variant::get::<ObjectPath>)
        .map(|path| path.as_str().to_owned())
        .filter(|path| path != "/")
}
