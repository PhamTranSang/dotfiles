use std::path::Path;

use super::{path_of, value_of};

#[test]
fn keeps_the_path() {
    let path = Path::new("/home/me/my pictures/a.png");
    let value = value_of(path).unwrap();
    assert_eq!(value, "\"/home/me/my pictures/a.png\" fill");
    assert_eq!(path_of(&value).as_deref(), Some(path));
    assert!(value_of(Path::new("/a$(b).png")).is_err());
    assert_eq!(path_of("none"), None);
}
