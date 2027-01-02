//! Changes what NetworkManager does. Each one returns when it is done, or says
//! what went wrong.

use std::time::Duration;

use gtk::glib;
use gtk::glib::variant::{ObjectPath, ToVariant};

use super::{ACTIVE, CONNECTION, DEVICE, MANAGER, ROOT, Settings, WIRELESS, settings};
use crate::models::network::{IpForm, Link, Network, Security, State};
use crate::services::bus::{Properties, Service, message};

const POLL: Duration = Duration::from_millis(250);
/// DHCP alone may take 45 seconds before NetworkManager gives up.
const CONNECT_POLLS: u32 = 60 * 4;
const FAILED: &str = "Could not connect";

pub async fn set_wifi(nm: &Service, on: bool) -> Result<(), String> {
    nm.set(ROOT, MANAGER, "WirelessEnabled", on)
        .await
        .map(drop)
        .map_err(|error| message(&error))
}

/// It refuses when the last scan was a moment ago; that is fine.
pub async fn scan(nm: &Service, device: &str) {
    let options = (Properties::new(),).to_variant();
    let _ = nm
        .call(device, WIRELESS, "RequestScan", Some(options), 10_000)
        .await;
}

/// Connects to a network for the first time.
pub async fn join(
    nm: &Service,
    device: &str,
    network: &Network,
    password: Option<&str>,
) -> Result<(), String> {
    let settings = new_wifi(network, password);
    let added = add(nm, settings, device, &network.access_point).await;
    added.map_err(|error| match password {
        Some(_) if error == FAILED => "Could not connect. Is the password right?".into(),
        _ => error,
    })
}

pub async fn disconnect(nm: &Service, device: &str) -> Result<(), String> {
    nm.call(device, DEVICE, "Disconnect", None, 30_000)
        .await
        .map(drop)
        .map_err(|error| message(&error))
}

/// `active` is the connection as it runs, not as it is saved.
pub async fn deactivate(nm: &Service, active: &str) -> Result<(), String> {
    let args = (object(active),).to_variant();
    nm.call(ROOT, MANAGER, "DeactivateConnection", Some(args), 30_000)
        .await
        .map(drop)
        .map_err(|error| message(&error))
}

pub async fn forget(nm: &Service, connection: &str) -> Result<(), String> {
    nm.call(connection, CONNECTION, "Delete", None, 10_000)
        .await
        .map(drop)
        .map_err(|error| message(&error))
}

/// Saves new IP settings and reconnects; if that fails, goes back.
pub async fn change_ip(
    nm: &Service,
    connection: &str,
    link: &Link,
    values: &IpForm,
) -> Result<(), String> {
    let old = settings(nm, connection)
        .await
        .map_err(|error| message(&error))?;
    let new = values.apply(&old)?;
    save(nm, connection, new).await?;
    if link.state != State::Connected {
        return Ok(());
    }
    if activate(nm, connection, &link.device, "/").await.is_ok() {
        return Ok(());
    }
    save(nm, connection, old).await?;
    match activate(nm, connection, &link.device, "/").await {
        Ok(()) => Err("Failed, old settings are back".to_owned()),
        Err(_) => Err("Old settings restored, not connected".to_owned()),
    }
}

/// Settings for a network that is not saved yet; NetworkManager adds the rest.
fn new_wifi(network: &Network, password: Option<&str>) -> Settings {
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

fn object(path: &str) -> ObjectPath {
    ObjectPath::try_from(path).expect("paths come from D-Bus")
}

async fn save(nm: &Service, connection: &str, settings: Settings) -> Result<(), String> {
    // 1: write to disk. Passwords that are left out stay as they are.
    let args = (settings, 1u32, Properties::new()).to_variant();
    nm.call(connection, CONNECTION, "Update2", Some(args), 30_000)
        .await
        .map(drop)
        .map_err(|error| message(&error))
}

pub async fn activate(
    nm: &Service,
    connection: &str,
    device: &str,
    target: &str,
) -> Result<(), String> {
    let args = (object(connection), object(device), object(target)).to_variant();
    let reply = nm
        .call(ROOT, MANAGER, "ActivateConnection", Some(args), 30_000)
        .await
        .map_err(|error| message(&error))?;
    let active: Option<(ObjectPath,)> = reply.get();
    match active {
        Some((active,)) if connected(nm, active.as_str()).await => Ok(()),
        _ => Err(FAILED.to_owned()),
    }
}

/// Saves a new connection and uses it; removes it again if it does not work.
pub async fn add(
    nm: &Service,
    settings: Settings,
    device: &str,
    target: &str,
) -> Result<(), String> {
    let args = (settings, object(device), object(target)).to_variant();
    let reply = nm
        .call(
            ROOT,
            MANAGER,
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
        .call(connection.as_str(), CONNECTION, "Delete", None, 10_000)
        .await;
    Err(FAILED.to_owned())
}

/// Waits until the connection works, fails or takes too long.
async fn connected(nm: &Service, active: &str) -> bool {
    for _ in 0..CONNECT_POLLS {
        let state = nm.get(active, ACTIVE, "State").await;
        match state.and_then(|state| state.get::<u32>()) {
            Some(2) => return true,
            Some(0 | 1) => glib::timeout_future(POLL).await,
            // Failed connections are removed soon.
            _ => return false,
        }
    }
    false
}
