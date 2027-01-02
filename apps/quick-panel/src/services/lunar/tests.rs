use super::from_solar;

fn lunar(year: i32, month: i32, day: i32) -> (i32, i32, bool) {
    let lunar = from_solar((year, month, day)).unwrap();
    (lunar.day, lunar.month, lunar.leap)
}

#[test]
fn finds_the_new_year() {
    // 1985 and 2007 differ from the Chinese calendar.
    for (year, month, day) in [
        (1968, 1, 29),
        (1985, 1, 21),
        (2007, 2, 17),
        (2024, 2, 10),
        (2025, 1, 29),
        (2026, 2, 17),
        (2027, 2, 6),
        (2030, 2, 2),
    ] {
        assert_eq!(lunar(year, month, day), (1, 1, false), "{year}");
        assert_eq!(lunar(year, month, day - 1).1, 12, "{year}");
    }
}

#[test]
fn finds_leap_months() {
    assert_eq!(lunar(2004, 3, 20), (30, 2, false));
    assert_eq!(lunar(2004, 3, 21), (1, 2, true));
    assert_eq!(lunar(2004, 4, 19), (1, 3, false));
    assert_eq!(lunar(2025, 7, 25), (1, 6, true));
    assert_eq!(lunar(2033, 12, 22), (1, 11, true));
}

#[test]
fn stays_in_the_checked_years() {
    assert!(from_solar((1967, 12, 31)).is_none());
    assert!(from_solar((1968, 1, 1)).is_some());
    assert!(from_solar((2053, 12, 31)).is_some());
    assert!(from_solar((2054, 1, 1)).is_none());
}
