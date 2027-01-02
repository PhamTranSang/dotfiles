//! Cables, Wi-Fi and VPNs.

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

/// IPv4 as the user edits it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IpForm {
    pub manual: bool,
    pub address: String,
    pub gateway: String,
    pub dns: String,
}
