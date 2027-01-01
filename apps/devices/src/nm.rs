//! Reads devices, networks and saved connections from NetworkManager.

use std::collections::HashMap;
use std::net::Ipv4Addr;

use gtk::glib;
use gtk::glib::variant::{ObjectPath, ToVariant, Variant};

use crate::bus::{Interfaces, Properties, Service, flag, number, path, text};

pub const SERVICE: &str = "org.freedesktop.NetworkManager";
pub const ROOT: &str = "/org/freedesktop/NetworkManager";
pub const MANAGER: &str = "org.freedesktop.NetworkManager";
pub const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
pub const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
pub const CONNECTION: &str = "org.freedesktop.NetworkManager.Settings.Connection";
pub const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Security {
    Open,
    /// Needs a password; the value is NetworkManager's `key-mgmt`.
    Password(&'static str),
    /// Company logins and old WEP networks.
    Unsupported,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    /// No cable, or switched off.
    #[default]
    Unavailable,
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Address {
    pub address: String,
    pub gateway: String,
    pub dns: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub device: String,
    pub interface: String,
    pub state: State,
    /// The saved connection in use, or the one that would be used.
    pub connection: Option<String>,
    pub speed: u32,
    pub ip: Option<Address>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub ssid: Vec<u8>,
    pub access_point: String,
    /// 0 to 3.
    pub bars: u8,
    pub security: Security,
    pub saved: Option<String>,
    pub in_use: bool,
}

impl Network {
    pub fn name(&self) -> String {
        String::from_utf8_lossy(&self.ssid).into_owned()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vpn {
    pub connection: String,
    pub name: String,
    pub active: Option<String>,
    pub state: State,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// False when NetworkManager is not running.
    pub running: bool,
    pub wifi_enabled: bool,
    pub wired: Vec<Link>,
    pub wifi: Option<Link>,
    pub networks: Vec<Network>,
    pub vpns: Vec<Vpn>,
}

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

/// Settings for a network that is not saved yet; NetworkManager adds the rest.
pub fn new_wifi(network: &Network, password: Option<&str>) -> Settings {
    let mut settings = Settings::from([
        (
            "connection".to_owned(),
            Properties::from([("id".to_owned(), network.name().to_variant())]),
        ),
        (
            "802-11-wireless".to_owned(),
            Properties::from([("ssid".to_owned(), network.ssid.to_variant())]),
        ),
    ]);
    if let (Security::Password(key), Some(password)) = (network.security, password) {
        settings.insert(
            "802-11-wireless-security".to_owned(),
            Properties::from([
                ("key-mgmt".to_owned(), key.to_variant()),
                ("psk".to_owned(), password.to_variant()),
            ]),
        );
    }
    settings
}

/// IPv4 as the user edits it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IpForm {
    pub manual: bool,
    pub address: String,
    pub gateway: String,
    pub dns: String,
}

impl IpForm {
    pub fn read(settings: &Settings, current: Option<&Address>) -> Self {
        let empty = Properties::new();
        let ipv4 = settings.get("ipv4").unwrap_or(&empty);
        let manual = text(ipv4, "method").as_deref() == Some("manual");
        let dns: Vec<String> = ipv4
            .get("dns-data")
            .and_then(Variant::get)
            .unwrap_or_default();
        let stored = ipv4
            .get("address-data")
            .and_then(Variant::get::<Vec<Properties>>)
            .and_then(|list| {
                let first = list.first()?;
                Some(format!(
                    "{}/{}",
                    text(first, "address")?,
                    number(first, "prefix")
                ))
            });
        // The current values are a good start for a fixed address.
        let current = current.cloned().unwrap_or_default();
        Self {
            manual,
            address: stored.unwrap_or(current.address),
            gateway: text(ipv4, "gateway").unwrap_or(if manual {
                String::new()
            } else {
                current.gateway
            }),
            dns: dns.join(", "),
        }
    }

    /// Writes the values into a copy of `settings`, or says what is wrong.
    pub fn apply(&self, settings: &Settings) -> Result<Settings, String> {
        let dns: Vec<&str> = self
            .dns
            .split([',', ' '])
            .filter(|part| !part.is_empty())
            .collect();
        if let Some(bad) = dns.iter().find(|dns| dns.parse::<Ipv4Addr>().is_err()) {
            return Err(format!("\"{bad}\" is not a DNS address"));
        }
        let mut settings = settings.clone();
        // The old forms win over the new ones when both are sent.
        for name in ["ipv4", "ipv6"] {
            if let Some(section) = settings.get_mut(name) {
                section.remove("addresses");
                section.remove("routes");
                if name == "ipv4" || section.contains_key("dns-data") {
                    section.remove("dns");
                }
            }
        }
        let ipv4 = settings.entry("ipv4".to_owned()).or_default();
        ipv4.remove("gateway");
        let mut addresses: Vec<Properties> = Vec::new();
        if self.manual {
            let (address, prefix) = parse_address(&self.address)?;
            addresses.push(Properties::from([
                ("address".to_owned(), address.to_string().to_variant()),
                ("prefix".to_owned(), prefix.to_variant()),
            ]));
            let gateway = self.gateway.trim();
            if !gateway.is_empty() {
                let gateway: Ipv4Addr = gateway
                    .parse()
                    .map_err(|_| format!("\"{gateway}\" is not a gateway address"))?;
                ipv4.insert("gateway".to_owned(), gateway.to_string().to_variant());
            }
        }
        let method = if self.manual { "manual" } else { "auto" };
        ipv4.insert("method".to_owned(), method.to_variant());
        ipv4.insert("address-data".to_owned(), addresses.to_variant());
        ipv4.insert("ignore-auto-dns".to_owned(), (!dns.is_empty()).to_variant());
        ipv4.insert("dns-data".to_owned(), dns.to_variant());
        Ok(settings)
    }
}

fn parse_address(text: &str) -> Result<(Ipv4Addr, u32), String> {
    let text = text.trim();
    let error = || format!("\"{text}\" is not an address like 192.168.1.10/24");
    let (address, prefix) = text.split_once('/').ok_or_else(error)?;
    let address = address.parse().map_err(|_| error())?;
    let prefix = prefix.parse().map_err(|_| error())?;
    if !(1..=32).contains(&prefix) {
        return Err(error());
    }
    Ok((address, prefix))
}

#[cfg(test)]
mod tests {
    use gtk::prelude::ToVariant;

    use super::{
        IpForm, KEY_802_1X, KEY_PSK, KEY_SAE, Properties, Security, Settings, flag, security, text,
    };

    fn form(manual: bool, address: &str, gateway: &str, dns: &str) -> IpForm {
        IpForm {
            manual,
            address: address.into(),
            gateway: gateway.into(),
            dns: dns.into(),
        }
    }

    fn old() -> Settings {
        let empty = Vec::<Vec<u32>>::new();
        Settings::from([(
            "ipv4".to_owned(),
            Properties::from([
                ("method".to_owned(), "auto".to_variant()),
                ("addresses".to_owned(), empty.to_variant()),
                ("dns".to_owned(), Vec::<u32>::new().to_variant()),
                ("dns-search".to_owned(), vec!["lan"].to_variant()),
            ]),
        )])
    }

    #[test]
    fn writes_a_fixed_address_and_drops_the_old_fields() {
        let new = form(true, "10.0.0.5/24", "10.0.0.1", "1.1.1.1, 8.8.8.8")
            .apply(&old())
            .unwrap();
        let ipv4 = &new["ipv4"];
        assert!(!ipv4.contains_key("addresses") && !ipv4.contains_key("dns"));
        assert!(ipv4.contains_key("dns-search"));
        assert_eq!(ipv4["address-data"].type_().as_str(), "aa{sv}");
        assert_eq!(ipv4["dns-data"].type_().as_str(), "as");
        let read = IpForm::read(&new, None);
        assert_eq!(
            read,
            form(true, "10.0.0.5/24", "10.0.0.1", "1.1.1.1, 8.8.8.8")
        );
    }

    #[test]
    fn automatic_removes_the_fixed_address() {
        let fixed = form(true, "10.0.0.5/24", "10.0.0.1", "1.1.1.1")
            .apply(&old())
            .unwrap();
        let auto = form(false, "junk", "junk", "").apply(&fixed).unwrap();
        let ipv4 = &auto["ipv4"];
        assert_eq!(text(ipv4, "method").unwrap(), "auto");
        assert!(!ipv4.contains_key("gateway"));
        assert_eq!(ipv4["address-data"].n_children(), 0);
        assert!(!flag(ipv4, "ignore-auto-dns"));
    }

    #[test]
    fn rejects_bad_addresses() {
        for bad in [
            "",
            "10.0.0.5",
            "10.0.0.5/0",
            "10.0.0.5/33",
            "10.0.0.256/24",
            "a/24",
        ] {
            assert!(form(true, bad, "", "").apply(&old()).is_err(), "{bad}");
        }
        assert!(form(true, "10.0.0.5/24", "x", "").apply(&old()).is_err());
        assert!(form(false, "", "", "1.1.1").apply(&old()).is_err());
        assert!(form(true, "10.0.0.5/24", "", "").apply(&old()).is_ok());
    }

    #[test]
    fn knows_what_a_network_asks_for() {
        assert_eq!(security(0, 0), Security::Open);
        assert_eq!(
            security(1, KEY_PSK | KEY_SAE),
            Security::Password("wpa-psk")
        );
        assert_eq!(security(1, KEY_SAE), Security::Password("sae"));
        assert_eq!(security(1, KEY_802_1X), Security::Unsupported);
        assert_eq!(security(1, 0), Security::Unsupported);
    }
}
