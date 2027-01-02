use super::{COLORS, value};

#[test]
fn finds_a_color() {
    assert_eq!(value(COLORS, "accent"), Some("#f0a040"));
    assert_eq!(value(COLORS, "on_accent"), Some("#1b1206"));
    assert_eq!(value(COLORS, "acc"), None);
}
