use super::{changed, value};

#[test]
fn changes_one_line() {
    let text =
        "# mine\noutput DP-1 mode 1x1\noutput DP-11 mode 2x2\noutput DP-1 bg \"/a b\" fill\n";
    assert_eq!(
        value(text, "output DP-1 bg").as_deref(),
        Some("\"/a b\" fill")
    );
    assert_eq!(value(text, "output DP"), None);
    let text = changed(text, "output DP-1 mode", Some("3x3"));
    assert!(text.starts_with("# mine\noutput DP-1 mode 3x3\noutput DP-11 mode 2x2\n"));
    let text = changed(&text, "output DP-1 bg", None);
    assert!(!text.contains("bg"));
    let text = changed(&text, "set $lock_after", Some("60"));
    assert!(text.ends_with("\nset $lock_after 60\n"));
}
