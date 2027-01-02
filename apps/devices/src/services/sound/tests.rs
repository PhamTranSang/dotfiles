use super::{State, parse};

const LIST: &str = r#"{
      "sinks":[{"index":1,"name":"hdmi","description":"LG"}],
      "sources":[
        {"index":1,"name":"hdmi.monitor","description":"Monitor","properties":{"device.class":"monitor"}},
        {"index":2,"name":"mic","description":"Built-in","mute":true,"active_port":"rear",
         "volume":{"l":{"value_percent":"30%"}},
         "properties":{"device.class":"sound","device.description":"Card"},
         "ports":[{"name":"front","description":"Front","availability":"not available"},
                  {"name":"rear","description":"Rear","availability":"available"},
                  {"name":"line","description":"Line","availability":"availability unknown"}]},
        {"index":3,"name":"usb","description":"USB mic","properties":{},"ports":[]}],
      "sink_inputs":[{"index":9,"sink":1,"mute":false,"volume":{"l":{"value_percent":"95%"}},
        "properties":{"application.name":"Firefox","media.name":"A video"}},
        {"index":10,"sink":1,"properties":{"application.name":"Firefox","media.name":"(null)"}},
        {"index":11,"sink":1,"corked":true,"properties":{"application.name":"Firefox","media.name":"Paused"}}],
      "source_outputs":[
        {"index":5,"source":2,"properties":{"application.id":"org.PulseAudio.pavucontrol"}},
        {"index":6,"source":2,"properties":{"application.process.binary":"obs","media.name":"obs"}}],
      "cards":[{"name":"c","active_profile":"off","properties":{},"profiles":{
        "off":{"description":"Off","priority":0,"available":true},
        "gone":{"description":"Gone","priority":9,"available":false},
        "duplex":{"description":"Duplex","priority":5,"available":true}}}]}"#;

#[test]
fn lists_microphones_without_monitors_and_unplugged_sockets() {
    let state = parse(LIST, "mic").unwrap();
    assert_eq!(state.microphone, Some((30, true)));
    let inputs: Vec<_> = state
        .inputs
        .iter()
        .map(|i| (i.label.as_str(), i.current))
        .collect();
    assert_eq!(
        inputs,
        [
            ("Rear — Card", true),
            ("Line — Card", false),
            ("USB mic", false)
        ]
    );
    assert_eq!(state.sources.len(), 2);
}

#[test]
fn lists_apps_and_skips_level_meters() {
    let state = parse(LIST, "mic").unwrap();
    assert_eq!(state.playing[0].app, "Firefox");
    assert_eq!(state.playing[0].detail, "A video");
    assert_eq!(state.playing[0].device, state.sinks[0].id);
    assert_eq!(state.playing[1].detail, "");
    assert_eq!(state.playing.len(), 2, "what is paused does not play");
    assert_eq!(state.recording.len(), 1);
    assert_eq!(state.recording[0].app, "obs");
    assert_eq!(state.recording[0].detail, "");
}

#[test]
fn lists_usable_device_modes_best_first() {
    let state = parse(LIST, "mic").unwrap();
    let ids: Vec<_> = state.cards[0].profiles.iter().map(|p| &p.id).collect();
    assert_eq!(ids, ["duplex", "off"]);
    assert!(parse("", "mic").is_none());
    assert_eq!(parse("{}", "mic"), Some(State::default()));
}
