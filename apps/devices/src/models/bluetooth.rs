//! Bluetooth devices, and what pairing asks.

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub path: String,
    pub name: String,
    pub icon: String,
    /// False for a device that only announces an address.
    pub named: bool,
    pub paired: bool,
    pub connected: bool,
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// False when bluetoothd is not running.
    pub running: bool,
    pub adapter: Option<String>,
    pub powered: bool,
    pub devices: Vec<Device>,
}

/// What the device being paired needs from the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Prompt {
    /// Type this code on the device.
    Show(String),
    /// Type the code that the device shows; true if only digits are allowed.
    Enter { digits: bool },
    /// Allow or reject, with the code to compare if there is one.
    Confirm(Option<String>),
}

/// The device that is being paired.
#[derive(Clone)]
pub struct Pairing {
    pub path: String,
    pub keyboard: bool,
}
