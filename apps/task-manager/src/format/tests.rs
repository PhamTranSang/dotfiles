use super::{bytes, duration};

#[test]
fn keeps_numbers_short() {
    let cases = [
        (0.0, "0 B"),
        (998.0, "998 B"),
        (1000.0, "1.0 KB"),
        (1536.0, "1.5 KB"),
        (150.0 * 1048576.0, "150 MB"),
        (1020.0 * 1048576.0, "1.0 GB"),
    ];
    for (value, text) in cases {
        assert_eq!(bytes(value), text);
    }
    assert_eq!(duration(3_700.0), "1:01");
    assert_eq!(duration(90_000.0), "1 day 1:00");
}
