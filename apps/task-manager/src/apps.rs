//! Groups processes into apps: what has a window, and what it started.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::sample::{Id, Process};

/// An installed app, from its desktop file.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Without ".desktop".
    pub id: String,
    pub name: String,
    /// The file name of its program.
    pub program: String,
    pub icon: Option<String>,
}

#[derive(Debug)]
pub struct App {
    /// Stays the same while the app runs.
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
    pub has_window: bool,
    /// Ending these ends the app.
    pub roots: Vec<Id>,
    /// Indexes of all its processes.
    pub members: Vec<usize>,
}

/// They start the apps of the desktop, and are not apps with children.
const STARTERS: [&str; 6] = [
    "systemd",
    "sway",
    "greetd",
    "login",
    "swayidle",
    "dbus-broker-launch",
];

/// Ending one of these ends the whole session.
pub fn holds_session(name: &str) -> bool {
    matches!(
        name,
        "systemd" | "sway" | "greetd" | "dbus-broker-launch" | "dbus-broker" | "(sd-pam)"
    )
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// `windows` maps processes to the app ids of their windows.
pub fn group(processes: &[Process], windows: &HashMap<i32, String>, entries: &[Entry]) -> Vec<App> {
    let by_pid: HashMap<i32, usize> = processes
        .iter()
        .enumerate()
        .map(|(index, process)| (process.id.pid, index))
        .collect();
    // The nearest process above that is an app of its own.
    let root = |mut index: usize| {
        let mut passed = HashSet::new();
        loop {
            let process = &processes[index];
            let parent = by_pid.get(&process.parent).copied();
            match parent {
                Some(parent)
                    if process.parent != 1
                        && !windows.contains_key(&process.id.pid)
                        && !STARTERS.contains(&processes[parent].name.as_str())
                        && passed.insert(index) =>
                {
                    index = parent;
                }
                _ => return index,
            }
        }
    };

    // Directories of apps with windows, for helpers that left their app.
    let mut homes = HashMap::new();
    for process in processes {
        let directory = process.program.parent();
        if windows.contains_key(&process.id.pid)
            && let Some(directory) = directory
            // Programs of many apps lie in a "bin".
            && directory.file_name().is_some_and(|name| name != "bin")
        {
            homes.insert(directory, process);
        }
    }

    let mut apps: HashMap<String, App> = HashMap::new();
    for (index, process) in processes.iter().enumerate() {
        if process.kernel {
            let app = apps.entry("kernel".into()).or_insert_with(|| App {
                key: "kernel".into(),
                name: "Linux kernel".into(),
                icon: None,
                has_window: false,
                roots: Vec::new(),
                members: Vec::new(),
            });
            app.members.push(index);
            continue;
        }
        let root = &processes[root(index)];
        let home = root.program.parent();
        let helps = home
            .filter(|_| !windows.contains_key(&root.id.pid))
            .and_then(|home| homes.get(home));
        let leader = helps.copied().unwrap_or(root);
        let window = windows.get(&leader.id.pid);
        let program = if leader.program.as_os_str().is_empty() {
            leader.name.clone()
        } else {
            leader.program.to_string_lossy().into_owned()
        };
        // Two scripts are two apps, although the same program runs them.
        let script = window.is_none() && runs_scripts(&program);
        let command = if script { &leader.command } else { "" };
        let key = format!("{}:{program}:{command}", leader.uid);
        let app = apps.entry(key.clone()).or_insert_with(|| {
            let window = window.map(String::as_str);
            let file = file_name(&leader.program);
            let entry = find(entries, &file, &leader.name, window).filter(|_| !script);
            App {
                key,
                name: match entry {
                    Some(entry) => entry.name.clone(),
                    None if script => script_name(leader),
                    None => leader.name.clone(),
                },
                icon: entry.and_then(|entry| entry.icon.clone()),
                has_window: false,
                roots: Vec::new(),
                members: Vec::new(),
            }
        });
        app.has_window |= window.is_some();
        if root.id == process.id {
            app.roots.push(process.id);
        }
        app.members.push(index);
    }
    apps.into_values().collect()
}

fn runs_scripts(program: &str) -> bool {
    let name = program.rsplit('/').next().unwrap_or_default();
    let name = name.trim_end_matches(|letter: char| letter.is_ascii_digit() || letter == '.');
    matches!(
        name,
        "sh" | "bash" | "dash" | "zsh" | "fish" | "python" | "node" | "perl" | "ruby" | "java"
    )
}

/// Such as "server.py (python3)".
fn script_name(process: &Process) -> String {
    let mut words = process.command.split(' ');
    let first = words.next().unwrap_or_default();
    if !first.ends_with(&process.name) {
        // The script has given its own name to the process.
        return process.name.clone();
    }
    // The code after an option such as -c is not a name.
    match words.next() {
        Some(word) if !word.is_empty() && !word.starts_with('-') => {
            let script = word.rsplit('/').next().unwrap_or(word);
            format!("{script} ({})", process.name)
        }
        _ => process.name.clone(),
    }
}

/// By the app id of its window, the file name of its program, or its name.
pub fn find<'a>(
    entries: &'a [Entry],
    program: &str,
    name: &str,
    window: Option<&str>,
) -> Option<&'a Entry> {
    entries
        .iter()
        .find(|entry| window.is_some_and(|id| id.eq_ignore_ascii_case(&entry.id)))
        // Before others with the same program, such as "alacritty -e nvim".
        .or_else(|| {
            let same = |entry: &&Entry| entry.id.eq_ignore_ascii_case(program);
            entries.iter().find(same)
        })
        .or_else(|| {
            entries.iter().find(|entry| {
                !entry.program.is_empty() && (entry.program == program || entry.program == name)
            })
        })
}

#[cfg(test)]
pub mod tests {
    use super::{Entry, Id, Process, find, group};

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
}
