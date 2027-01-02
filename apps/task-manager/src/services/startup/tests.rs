use std::path::Path;

use super::{Reader, list, runs};
use crate::models::process::Process;
use crate::services::apps;

#[test]
fn reads_the_config_of_sway() {
    let text = "# exec not-this\n\
                    set $menu wofi --show drun\n\
                    set $me alice\n\
                    exec swayidle -w \\\n    timeout 300 'lock me'\n\
                    bindsym $mod+d exec $menu\n\
                    exec_always ~/bin/wallpaper\n\
                    exec --no-startup-id env QT=1 flameshot\n\
                    bar {\n  swaybar_command waybar\n}\n\
                    exec hash thing 2>/dev/null && \\\n  thing --now\n\
                    exec $menu\n";
    let mut reader = Reader::default();
    reader.parse(text, Path::new("/x/config"));
    let found: Vec<(&str, &str, bool)> = reader
        .starts
        .iter()
        .map(|start| (start.program.as_str(), start.source.as_str(), start.always))
        .collect();
    assert_eq!(
        found,
        [
            ("swayidle", "config:4", false),
            ("wallpaper", "config:7", true),
            ("flameshot", "config:8", false),
            ("waybar", "config:10", true),
            ("thing", "config:12", false),
            ("wofi", "config:14", false),
        ]
    );
    assert_eq!(
        reader.starts[0].command,
        "swayidle -w timeout 300 'lock me'"
    );
    assert_eq!(reader.starts[5].command, "wofi --show drun");
}

#[test]
fn finds_the_process_of_a_command() {
    let check = |config: &str, running: &str| {
        let mut reader = Reader::default();
        reader.parse(&format!("exec {config}"), Path::new("/x/config"));
        let process = Process {
            command: running.into(),
            ..apps::tests::process(9, 1, "x", "")
        };
        runs(&process, &reader.starts[0])
    };
    assert!(check("fcitx5 -d", "fcitx5 -d"));
    assert!(check("env QT=1 flameshot", "flameshot"));
    assert!(check("waybar", "/usr/bin/waybar -b bar-0"));
    assert!(check(
        "swayidle -w timeout 300 '~/lock'",
        "swayidle -w timeout 300 ~/lock"
    ));
    assert!(check(
        "~/bin/watch --all",
        "/bin/bash /home/me/bin/watch --all"
    ));
    assert!(!check(
        "systemctl --user import-environment A",
        "systemctl --user show"
    ));
    assert!(!check("mako", "nvim mako.conf"));
}

#[test]
fn follows_includes() {
    let here = std::env::temp_dir().join(format!("startup-test-{}", std::process::id()));
    std::fs::create_dir_all(here.join("more")).unwrap();
    std::fs::write(here.join("config"), "include more/*.conf\ninclude config\n").unwrap();
    for (name, text) in [
        ("b.conf", "exec b"),
        ("a.conf", "exec a"),
        ("c.old", "exec c"),
    ] {
        std::fs::write(here.join("more").join(name), text).unwrap();
    }
    let found = list(&here.join("config"));
    std::fs::remove_dir_all(&here).unwrap();
    let found: Vec<&str> = found.iter().map(|start| start.program.as_str()).collect();
    assert_eq!(found, ["a", "b"]);
}
