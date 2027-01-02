use super::parse;

#[test]
fn reads_and_writes_a_monitor() {
    let json = r#"[{"name":"DP-1","make":"LG","model":"Wide","active":true,
            "current_mode":{"width":2560,"height":1080,"refresh":59978},
            "modes":[{"width":1920,"height":1080,"refresh":60000},
                     {"width":2560,"height":1080,"refresh":59978},
                     {"width":2560,"height":1080,"refresh":74991}],
            "scale":1.25,"transform":"normal","rect":{"x":0,"y":0,"width":2048,"height":864}},
            {"name":"HDMI-A-2","active":false}]"#;
    let mut outputs = parse(&serde_json::from_str(json).unwrap());
    assert_eq!(outputs.len(), 1);
    let output = &mut outputs[0];
    assert_eq!(output.modes[0], (2560, 1080, 74991));
    assert_eq!(output.size(), (2048, 864));
    assert_eq!(
        output.values(),
        "2560x1080@59.978Hz position 0 0 scale 1.25 transform normal"
    );
    output.turn = "270".into();
    assert_eq!(output.size(), (864, 2048));
}
