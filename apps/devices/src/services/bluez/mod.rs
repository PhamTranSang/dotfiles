//! Reads adapters and devices from BlueZ over D-Bus, and changes them.

pub mod pairing;

use std::collections::HashMap;

use gtk::glib;
use gtk::glib::variant::{ObjectPath, ToVariant, Variant};

use crate::models::bluetooth::{Device, Snapshot};
use crate::services::bus::{Interfaces, Service, flag, message, text};

pub const SERVICE: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";

pub async fn snapshot(bluez: &Service) -> Snapshot {
    match bluez.objects("/").await {
        Some(objects) => build(objects),
        None => Snapshot::default(),
    }
}

fn build(objects: HashMap<ObjectPath, Interfaces>) -> Snapshot {
    let adapter = objects
        .iter()
        .filter(|(_, interfaces)| interfaces.contains_key(ADAPTER))
        .map(|(path, _)| path.as_str().to_owned())
        .min();
    let Some(adapter) = adapter else {
        return Snapshot {
            running: true,
            ..Default::default()
        };
    };
    let prefix = format!("{adapter}/");
    let mut powered = false;
    let mut devices = Vec::new();
    for (path, interfaces) in &objects {
        if path.as_str() == adapter {
            powered = flag(&interfaces[ADAPTER], "Powered");
        } else if let Some(device) = interfaces.get(DEVICE)
            && path.as_str().starts_with(&prefix)
        {
            devices.push(read_device(path.as_str(), device, interfaces));
        }
    }
    // Not by connection state: rows must not move under the pointer.
    devices.sort_by_key(|d| (d.name.to_lowercase(), d.path.clone()));
    Snapshot {
        running: true,
        adapter: Some(adapter),
        powered,
        devices,
    }
}

fn read_device(path: &str, device: &HashMap<String, Variant>, all: &Interfaces) -> Device {
    let address = text(device, "Address").unwrap_or_default();
    let connected = flag(device, "Connected");
    let battery = all
        .get(BATTERY)
        .and_then(|battery| battery.get("Percentage")?.get::<u8>())
        .or_else(|| hid_battery(&address));
    Device {
        path: path.to_owned(),
        name: text(device, "Alias").unwrap_or(address),
        icon: text(device, "Icon").unwrap_or_default(),
        named: text(device, "Name").is_some(),
        paired: flag(device, "Paired"),
        connected,
        battery: battery.filter(|_| connected),
    }
}

/// Some keyboards report their battery to the kernel only.
fn hid_battery(address: &str) -> Option<u8> {
    if address.is_empty() || !address.chars().all(|c| c.is_ascii_hexdigit() || c == ':') {
        return None;
    }
    let base = format!(
        "/sys/class/power_supply/hid-{}-battery",
        address.to_lowercase()
    );
    let read = |file| std::fs::read_to_string(format!("{base}/{file}")).ok();
    if read("online")?.trim() != "1" {
        return None;
    }
    read("capacity")?.trim().parse().ok()
}

pub async fn set_power(bus: &Service, adapter: &str, on: bool) -> Result<(), String> {
    done(bus.set(adapter, ADAPTER, "Powered", on).await)
}

pub async fn connect(bus: &Service, device: &str) -> Result<(), String> {
    done(bus.call(device, DEVICE, "Connect", None, 30_000).await)
}

pub async fn disconnect(bus: &Service, device: &str) -> Result<(), String> {
    done(bus.call(device, DEVICE, "Disconnect", None, 30_000).await)
}

/// Without a name it gets back its own.
pub async fn rename(bus: &Service, device: &str, name: &str) -> Result<(), String> {
    done(bus.set(device, DEVICE, "Alias", name).await)
}

pub async fn forget(bus: &Service, adapter: &str, device: &str) -> Result<(), String> {
    let object = ObjectPath::try_from(device).expect("path from BlueZ");
    let args = Some((object,).to_variant());
    done(
        bus.call(adapter, ADAPTER, "RemoveDevice", args, 10_000)
            .await,
    )
}

/// BlueZ also stops the scan by itself when the app closes.
pub async fn start_scan(bus: &Service, adapter: &str) -> Result<(), String> {
    done(
        bus.call(adapter, ADAPTER, "StartDiscovery", None, 10_000)
            .await,
    )
}

pub async fn stop_scan(bus: &Service, adapter: &str) {
    let _ = bus
        .call(adapter, ADAPTER, "StopDiscovery", None, 10_000)
        .await;
}

fn done(result: Result<Variant, glib::Error>) -> Result<(), String> {
    result.map(drop).map_err(|error| message(&error))
}
