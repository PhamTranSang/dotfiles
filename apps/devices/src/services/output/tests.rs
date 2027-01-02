use super::{parse_outputs, parse_sink};

const SINKS: &str = r#"[{"name":"hdmi","mute":true,"active_port":"p1",
        "volume":{"front-left":{"value_percent":"40%"},"front-right":{"value_percent":"60%"}},
        "properties":{"device.name":"card0"}}]"#;

#[test]
fn reads_the_default_sink() {
    let sink = parse_sink(SINKS, "hdmi").unwrap();
    assert_eq!(sink.level, (60, true));
    assert!(parse_sink(SINKS, "other").is_none());
    assert!(parse_sink("", "hdmi").is_none());
}

#[test]
fn marks_the_current_output() {
    let rows =
        "LG\tcard\tcard0\toutput:x\tp1\nLine\tcard\tcard0\toutput:y\tp2\nJBL\tsink\tbluez\t\t\nbad";
    let sink = parse_sink(SINKS, "hdmi");
    let outputs = parse_outputs(rows, sink.as_ref(), "hdmi");
    let current: Vec<bool> = outputs.iter().map(|o| o.current).collect();
    assert_eq!(current, [true, false, false]);
    assert_eq!(outputs[1].select, ["select-card", "card0", "p2"]);
    assert_eq!(outputs[2].select, ["select-sink", "bluez"]);
    assert!(parse_outputs(rows, None, "bluez")[2].current);
}
