//! Groups processes into apps: what has a window, and what it started.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use gtk::gio;
use gtk::prelude::{AppInfoExt, IconExt};

use crate::models::process::{App, Entry, Process};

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

/// The installed apps; those of the menu first.
pub fn entries() -> Vec<Entry> {
    let mut apps = gio::AppInfo::all();
    apps.sort_by_key(|app| !app.should_show());
    apps.iter()
        .map(|app| {
            let id = app.id().unwrap_or_default();
            let program = app.executable();
            let program = program.as_deref().and_then(Path::file_name);
            Entry {
                id: id.trim_end_matches(".desktop").to_owned(),
                name: app.name().into(),
                program: program
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                icon: app
                    .icon()
                    .and_then(|icon| IconExt::to_string(&icon))
                    .map(Into::into),
            }
        })
        .collect()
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
pub mod tests;
