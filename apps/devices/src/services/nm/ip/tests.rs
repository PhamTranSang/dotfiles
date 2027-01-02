use gtk::prelude::ToVariant;

use super::{IpForm, Properties, Settings, text};
use crate::services::bus::flag;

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
