use super::rate;

#[test]
fn names_a_rate() {
    assert_eq!(rate(59978), "59.98 Hz");
    assert_eq!(rate(60000), "60 Hz");
}
