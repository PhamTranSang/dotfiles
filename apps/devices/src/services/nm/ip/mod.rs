//! The IPv4 settings of a connection: reads, checks and writes them.

use std::net::Ipv4Addr;

use gtk::glib::variant::{ToVariant, Variant};

use super::Settings;
use crate::models::network::{Address, IpForm};
use crate::services::bus::{Properties, number, text};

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
mod tests;
