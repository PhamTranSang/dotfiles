use super::{Cursor, IMAGE, Tint, images, parts};

/// One image of 2 x 2: dark body, body, light outline, green.
fn file() -> Vec<u8> {
    let mut file = b"Xcur".to_vec();
    for number in [
        16, 0x1_0000, 1, IMAGE, 24, 28, 36, IMAGE, 24, 1, 2, 2, 0, 0, 0,
    ] {
        file.extend(u32::to_le_bytes(number));
    }
    file.extend([
        0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255, 0, 200, 0, 255,
    ]);
    file
}

#[test]
fn colors_body_and_outline() {
    let mut file = file();
    Tint::new(&file, "#f0a040").unwrap().apply(&mut file);
    let pixels = &file[images(&file)[0].pixels()];
    assert_eq!(pixels[0..4], [0x40, 0xa0, 0xf0, 255]);
    assert_eq!(pixels[8..12], [20, 20, 20, 255]);
    assert_eq!(pixels[12..16], [0, 200, 0, 255]);
}

#[test]
fn survives_a_broken_file() {
    assert!(images(b"Xcur").is_empty());
    assert!(images(b"PNG").is_empty());
    let file = file();
    for end in 0..file.len() {
        assert!(images(&file[..end]).is_empty());
    }
}

#[test]
fn reads_the_name_of_a_copy() {
    assert_eq!(
        parts("Colored-f0a040-Breeze-Light"),
        Some(("f0a040", "Breeze-Light"))
    );
    assert_eq!(parts("Adwaita"), None);
}

#[test]
fn keeps_the_color_only_for_the_same_theme() {
    let black = Cursor {
        theme: "a".into(),
        color: Some("#1a1a1a".into()),
        size: 32,
    };
    assert_eq!(black.clone().with_theme("a"), black);
    let other = black.with_theme("white");
    assert_eq!((other.color, other.size), (None, 32));
}
