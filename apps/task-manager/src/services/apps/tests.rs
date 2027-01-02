use super::{Entry, Process, find, group};
use crate::models::process::Id;

pub fn process(pid: i32, parent: i32, name: &str, program: &str) -> Process {
    Process {
        id: Id { pid, start: 1 },
        parent,
        kernel: pid == 2 || parent == 2,
        name: name.into(),
        command: program.into(),
        program: program.into(),
        uid: 1000,
        user: "me".into(),
        state: 'S',
        threads: 1,
        cpu: 1.0,
        memory: 1,
        disk: None,
        gpu: None,
    }
}

#[test]
fn prefers_the_entry_of_the_program() {
    let entry = |id: &str| Entry {
        id: id.into(),
        name: id.into(),
        program: "alacritty".into(),
        icon: None,
    };
    let entries = [entry("nvim"), entry("Alacritty")];
    let found = |window| {
        let entry = find(&entries, "alacritty", "alacritty", window);
        entry.map(|entry| entry.id.as_str())
    };
    assert_eq!(found(Some("notes")), Some("Alacritty"));
    assert_eq!(found(Some("nvim")), Some("nvim"));
    assert_eq!(found(None), Some("Alacritty"));
}

#[test]
fn groups_like_a_user_would() {
    let mut processes = [
        process(1, 0, "systemd", ""),
        process(2, 0, "kthreadd", ""),
        process(3, 2, "kworker/0", ""),
        process(10, 1, "sway", "/usr/bin/sway"),
        process(11, 10, "waybar", "/usr/bin/waybar"),
        process(20, 10, "alacritty", "/usr/bin/alacritty"),
        process(21, 20, "zsh", "/usr/bin/zsh"),
        process(22, 21, "cargo", "/usr/bin/cargo"),
        // Started from the shell, but with a window of its own.
        process(30, 21, "firefox", "/usr/lib/firefox/firefox"),
        process(31, 30, "Web Content", "/usr/lib/firefox/firefox"),
        process(32, 1, "crashhelper", "/usr/lib/firefox/crashhelper"),
        // Scripts that have nothing in common but Python.
        process(50, 1, "python3", "/usr/bin/python3.14"),
        process(51, 1, "python3", "/usr/bin/python3.14"),
        // A second window of the same app.
        process(40, 10, "alacritty", "/usr/bin/alacritty"),
    ];
    for (process, script) in processes[11..13].iter_mut().zip(["a.py", "b.py"]) {
        process.command = format!("python3 /home/me/{script} --fast");
    }
    let windows = [(20, "Alacritty"), (40, "Alacritty"), (30, "firefox")]
        .map(|(pid, id)| (pid, id.to_owned()))
        .into();
    let entries = [Entry {
        id: "firefox".into(),
        name: "Firefox Web Browser".into(),
        program: "firefox".into(),
        icon: Some("firefox".into()),
    }];
    let apps = group(&processes, &windows, &entries);
    let app = |name: &str| {
        let app = apps.iter().find(|app| app.name == name).expect(name);
        let mut members: Vec<i32> = app
            .members
            .iter()
            .map(|&index| processes[index].id.pid)
            .collect();
        let mut roots: Vec<i32> = app.roots.iter().map(|id| id.pid).collect();
        members.sort();
        roots.sort();
        (app.has_window, members, roots)
    };
    assert_eq!(app("alacritty"), (true, vec![20, 21, 22, 40], vec![20, 40]));
    assert_eq!(
        app("Firefox Web Browser"),
        (true, vec![30, 31, 32], vec![30, 32])
    );
    assert_eq!(app("waybar"), (false, vec![11], vec![11]));
    assert_eq!(app("sway"), (false, vec![10], vec![10]));
    assert_eq!(app("Linux kernel"), (false, vec![2, 3], vec![]));
    assert_eq!(app("a.py (python3)"), (false, vec![50], vec![50]));
    assert_eq!(app("b.py (python3)"), (false, vec![51], vec![51]));
    assert_eq!(apps.len(), 8);
}

#[test]
fn keeps_apps_from_one_directory_apart() {
    let processes = [
        process(1, 0, "systemd", ""),
        process(10, 1, "settings", "/home/me/.local/bin/settings"),
        process(11, 1, "task-manager", "/home/me/.local/bin/task-manager"),
        process(12, 1, "quick-panel", "/home/me/.local/bin/quick-panel"),
        process(20, 1, "writer", "/opt/office/writer"),
        process(21, 1, "sheets", "/opt/office/sheets"),
    ];
    let windows = [10, 11, 20, 21].map(|pid| (pid, pid.to_string())).into();
    let apps = group(&processes, &windows, &[]);
    assert!(apps.iter().all(|app| app.members.len() == 1));
    assert_eq!(apps.len(), processes.len());
}
