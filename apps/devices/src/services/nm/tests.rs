use super::{KEY_802_1X, KEY_PSK, KEY_SAE, Security, security};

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
