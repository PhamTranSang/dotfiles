//! Reads devices, networks and saved connections from NetworkManager.

pub mod connect;
mod ip;

use std::collections::HashMap;

use gtk::glib;
use gtk::glib::variant::{ObjectPath, Variant};

use crate::models::network::{Address, Link, Network, Security, Snapshot, State, Vpn};
use crate::services::bus::{Interfaces, Properties, Service, flag, number, path, text};

pub const SERVICE: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const MANAGER: &str = "org.freedesktop.NetworkManager";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const CONNECTION: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const WIRED: &str = "org.freedesktop.NetworkManager.Device.Wired";
const ACCESS_POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
const IP4: &str = "org.freedesktop.NetworkManager.IP4Config";

const KEY_PSK: u32 = 0x100;
const KEY_802_1X: u32 = 0x200;
const KEY_SAE: u32 = 0x400;
const KEY_EAP_192: u32 = 0x2000;
const PRIVACY: u32 = 0x1;

/// A connection: its settings, by section.
pub type Settings = HashMap<String, Properties>;

pub async fn settings(nm: &Service, connection: &str) -> Result<Settings, glib::Error> {
    let reply = nm
        .call(connection, CONNECTION, "GetSettings", None, 5_000)
        .await?;
    Ok(reply.get().map(|(settings,)| settings).unwrap_or_default())
}

pub async fn snapshot(nm: &Service) -> Snapshot {
    let Some(objects) = nm.objects("/org/freedesktop").await else {
        return Snapshot::default();
    };
    let mut saved = HashMap::new();
    for (path, interfaces) in &objects {
        if interfaces.contains_key(CONNECTION)
            && let Ok(settings) = settings(nm, path.as_str()).await
        {
            saved.insert(path.as_str().to_owned(), settings);
        }
    }
    build(&objects, &saved)
}

fn build(objects: &HashMap<ObjectPath, Interfaces>, saved: &HashMap<String, Settings>) -> Snapshot {
    let find = |path: &str, interface: &str| -> Option<&Properties> {
        ObjectPath::try_from(path)
            .ok()
            .and_then(|path| objects.get(&path)?.get(interface))
    };
    let Some(manager) = find(ROOT, MANAGER) else {
        return Snapshot::default();
    };
    let mut snapshot = Snapshot {
        running: true,
        wifi_enabled: flag(manager, "WirelessEnabled"),
        ..Default::default()
    };
    let mut paths: Vec<&ObjectPath> = objects.keys().collect();
    paths.sort_by_key(|path| path.as_str().to_owned());

    for object in &paths {
        let interfaces = &objects[*object];
        let Some(device) = interfaces.get(DEVICE) else {
            continue;
        };
        let active = path(device, "ActiveConnection").and_then(|path| find(&path, ACTIVE));
        let link = Link {
            device: object.as_str().to_owned(),
            interface: text(device, "Interface").unwrap_or_default(),
            state: match number(device, "State") {
                100 => State::Connected,
                40..100 => State::Connecting,
                30 | 110 | 120 => State::Disconnected,
                _ => State::Unavailable,
            },
            connection: active
                .and_then(|active| path(active, "Connection"))
                .or_else(|| {
                    let known = device.get("AvailableConnections")?;
                    let known: Vec<ObjectPath> = known.get()?;
                    known.first().map(|path| path.as_str().to_owned())
                }),
            speed: interfaces
                .get(WIRED)
                .map_or(0, |wired| number(wired, "Speed")),
            ip: path(device, "Ip4Config")
                .and_then(|path| find(&path, IP4))
                .and_then(read_address),
        };
        // Docker and VPN interfaces have other types.
        match number(device, "DeviceType") {
            1 if number(device, "State") > 10 => snapshot.wired.push(link),
            2 if snapshot.wifi.is_none() => {
                let wireless = interfaces.get(WIRELESS);
                let used = wireless.and_then(|w| path(w, "ActiveAccessPoint"));
                let visible: Vec<ObjectPath> = wireless
                    .and_then(|w| w.get("AccessPoints")?.get())
                    .unwrap_or_default();
                let points = visible.iter().filter_map(|path| {
                    let point = objects.get(path)?.get(ACCESS_POINT)?;
                    Some((path.as_str(), point))
                });
                snapshot.networks = read_networks(points, used.as_deref(), saved);
                snapshot.wifi = Some(link);
            }
            _ => {}
        }
    }

    for (connection, settings) in saved {
        let Some(section) = settings.get("connection") else {
            continue;
        };
        if !matches!(text(section, "type").as_deref(), Some("vpn" | "wireguard")) {
            continue;
        }
        let active = paths.iter().find_map(|object| {
            let active = objects[*object].get(ACTIVE)?;
            (path(active, "Connection").as_ref() == Some(connection))
                .then(|| (object.as_str().to_owned(), number(active, "State")))
        });
        snapshot.vpns.push(Vpn {
            connection: connection.clone(),
            name: text(section, "id").unwrap_or_default(),
            state: match active {
                Some((_, 2)) => State::Connected,
                Some((_, 1)) => State::Connecting,
                _ => State::Disconnected,
            },
            active: active.map(|(path, _)| path),
        });
    }
    snapshot.vpns.sort_by_key(|vpn| vpn.name.to_lowercase());
    snapshot
}

fn read_address(config: &Properties) -> Option<Address> {
    let addresses: Vec<Properties> = config.get("AddressData")?.get()?;
    let first = addresses.first()?;
    let dns: Vec<Properties> = config
        .get("NameserverData")
        .and_then(Variant::get)
        .unwrap_or_default();
    Some(Address {
        address: format!("{}/{}", text(first, "address")?, number(first, "prefix")),
        gateway: text(config, "Gateway").unwrap_or_default(),
        dns: dns.iter().filter_map(|dns| text(dns, "address")).collect(),
    })
}

/// One entry per name: a network often has several access points.
fn read_networks<'a>(
    points: impl Iterator<Item = (&'a str, &'a Properties)>,
    used: Option<&str>,
    saved: &HashMap<String, Settings>,
) -> Vec<Network> {
    let mut best: HashMap<Vec<u8>, (u8, Network)> = HashMap::new();
    for (path, point) in points {
        let ssid: Vec<u8> = point.get("Ssid").and_then(Variant::get).unwrap_or_default();
        // A hidden network has no name to show.
        if ssid.iter().all(|byte| *byte == 0) {
            continue;
        }
        let in_use = used == Some(path);
        let strength = point.get("Strength").and_then(Variant::get).unwrap_or(0u8);
        if let Some((other, network)) = best.get(&ssid)
            && !in_use
            && (network.in_use || *other >= strength)
        {
            continue;
        }
        let known = saved.iter().find(|(_, settings)| {
            settings
                .get("802-11-wireless")
                .and_then(|wifi| wifi.get("ssid")?.get::<Vec<u8>>())
                .as_ref()
                == Some(&ssid)
        });
        let network = Network {
            access_point: path.to_owned(),
            bars: (strength / 25).min(3),
            security: security(
                number(point, "Flags"),
                number(point, "WpaFlags") | number(point, "RsnFlags"),
            ),
            saved: known.map(|(path, _)| path.clone()),
            in_use,
            ssid: ssid.clone(),
        };
        best.insert(ssid, (strength, network));
    }
    let mut networks: Vec<Network> = best.into_values().map(|(_, network)| network).collect();
    // Not by strength: rows must not move under the pointer.
    networks.sort_by_key(|n| (!n.in_use, n.saved.is_none(), n.name().to_lowercase()));
    networks
}

fn security(flags: u32, keys: u32) -> Security {
    if keys & KEY_PSK != 0 {
        Security::Password("wpa-psk")
    } else if keys & KEY_SAE != 0 {
        Security::Password("sae")
    } else if keys & (KEY_802_1X | KEY_EAP_192) != 0 || (keys == 0 && flags & PRIVACY != 0) {
        Security::Unsupported
    } else {
        Security::Open
    }
}

#[cfg(test)]
mod tests;
