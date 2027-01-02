use super::Devices;

#[test]
fn reads_the_values() {
    let json = r#"[{"type":"keyboard","repeat_delay":300,"repeat_rate":40},
            {"type":"pointer"},
            {"type":"pointer","libinput":{"accel_speed":-0.5,"accel_profile":"flat",
             "natural_scroll":"enabled"}}]"#;
    let devices = Devices(serde_json::from_str(json).unwrap());
    assert!(devices.has("keyboard") && devices.has("pointer"));
    assert!(!devices.has("touchpad"));
    assert_eq!(devices.value("keyboard", "repeat_delay"), Some(300.0));
    assert_eq!(devices.value("keyboard", "repeat_rate"), Some(40.0));
    assert_eq!(devices.value("pointer", "pointer_accel"), Some(-0.5));
    assert_eq!(devices.value("pointer", "accel_profile"), Some(0.0));
    assert_eq!(devices.value("pointer", "natural_scroll"), Some(1.0));
    assert_eq!(devices.value("pointer", "tap"), None);
}
