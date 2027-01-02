use super::Shot;

#[test]
fn reads_a_picture() {
    // The first color is also a line break, which belongs to the pixels.
    let file = b"P6\n2 1\n255\n\n\x02\x03\xff\x00\x10";
    let shot = Shot::parse(file).unwrap();
    assert_eq!(shot.color(0, 0), Some([10, 2, 3]));
    assert_eq!(shot.color(1, 0), Some([255, 0, 16]));
    for (x, y) in [(2, 0), (0, 1), (-1, 0)] {
        assert_eq!(shot.color(x, y), None);
    }
    assert!(Shot::parse(&file[..file.len() - 1]).is_none());
    assert!(Shot::parse(b"").is_none());
}
