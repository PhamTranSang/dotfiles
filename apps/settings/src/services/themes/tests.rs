use gtk::gdk;
use kit_ui::theme;

use super::{NAMES, THEMES, css};

#[test]
fn writes_all_colors() {
    for name in ["on_accent", "faint"].iter().chain(&NAMES) {
        let css = css(&THEMES[0], None);
        assert!(theme::value(&css, name).is_some(), "{name}");
        assert!(theme::value(theme::COLORS, name).is_some(), "{name}");
    }
    let css = css(&THEMES[0], Some("#1793d1"));
    assert_eq!(theme::value(&css, "accent"), Some("#1793d1"));
    assert_eq!(theme::value(&css, "on_accent"), Some("#ffffff"));
}

#[test]
fn text_is_readable() {
    let light = |color: &str| {
        let color = gdk::RGBA::parse(color).unwrap();
        let part = |part: f32| match part {
            part if part <= 0.04045 => part / 12.92,
            part => ((part + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * part(color.red()) + 0.7152 * part(color.green()) + 0.0722 * part(color.blue())
    };
    // The contrast of WCAG.
    let contrast = |one: &str, other: &str| {
        let (one, other) = (light(one), light(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    };
    for theme in &THEMES {
        let terminal = theme.terminal();
        assert!(contrast(&terminal[0], &terminal[1]) >= 4.0, "{}", theme.id);
        for (text, least) in [
            ("text", 6.0),
            ("quiet", 3.5),
            ("accent", 2.8),
            ("danger", 3.0),
        ] {
            for ground in ["ground", "list", "raised"] {
                let found = contrast(&theme.color(text), &theme.color(ground));
                assert!(found >= least, "{} {text} {ground} {found}", theme.id);
            }
        }
    }
}
