use super::{line_of, parse, program, replaced, simple};

#[test]
fn switches_a_line() {
    let on = "exec --no-startup-id env A=1 flameshot";
    let off = "#off exec --no-startup-id env A=1 flameshot";
    assert_eq!(parse(on), Some((true, "env A=1 flameshot")));
    assert_eq!(parse(off), Some((false, "env A=1 flameshot")));
    assert_eq!(parse("# exec nothing"), None);
    assert_eq!(line_of(false, "env A=1 flameshot"), off);
    let text = format!("# a\n{on}\nset $b 1\n");
    assert_eq!(
        replaced(&text, on, Some(off)),
        format!("# a\n{off}\nset $b 1\n")
    );
    assert_eq!(replaced(&text, on, None), "# a\nset $b 1\n");
}

#[test]
fn makes_a_command() {
    assert_eq!(program("env A=1 /usr/bin/flameshot -x"), "flameshot");
    assert_eq!(simple("firefox %u").as_deref(), Some("firefox"));
    assert_eq!(simple("sh -c \"a; b\""), None);
}
