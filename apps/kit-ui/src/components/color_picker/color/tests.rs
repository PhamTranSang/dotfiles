use super::{Color, TAU, parse};

#[test]
fn reads_codes() {
    assert_eq!(parse("#ff0033"), Some([1.0, 0.0, 0.2]));
    assert_eq!(parse(" FF0033 "), Some([1.0, 0.0, 0.2]));
    for text in ["", "#fff", "#ff003", "#ff00zz", "+f0033", "red"] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn every_code_survives_the_wheel() {
    for code in ["#000000", "#ffffff", "#1793d1", "#5b9cf5", "#010203"] {
        let color = Color::from_rgb(parse(code).unwrap());
        assert_eq!(color.hex(), code);
        let (x, y) = color.place();
        assert_eq!(color.at(x, y).hex(), code);
    }
}

#[test]
fn red_is_right_and_green_above() {
    let white = Color {
        value: 1.0,
        ..Color::default()
    };
    assert_eq!(white.at(1.0, 0.0).hex(), "#ff0000");
    // Beyond the edge counts as the edge.
    assert_eq!(white.at(3.0, 0.0).hex(), "#ff0000");
    let third = TAU / 3.0;
    assert_eq!(white.at(third.cos(), -third.sin()).hex(), "#00ff00");
}

#[test]
fn black_keeps_its_hue() {
    let blue = Color::from_rgb([0.0, 0.0, 1.0]);
    let black = Color::from_rgb([0.0; 3]).or(blue);
    assert_eq!(black.hex(), "#000000");
    assert_eq!((black.hue, black.saturation), (blue.hue, 1.0));
}
