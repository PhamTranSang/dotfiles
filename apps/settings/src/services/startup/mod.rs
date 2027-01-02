//! What sway starts at login, from the "exec" lines in the settings. Those in
//! `sway/config` belong to the desktop itself.

use gtk::gio;
use gtk::prelude::AppInfoExt;

use crate::services::store;

const EXEC: &str = "exec --no-startup-id ";
/// Before the line of an app that is switched off.
const OFF: &str = "#off ";

/// One line.
#[derive(Clone)]
pub struct Entry {
    line: String,
    pub on: bool,
    pub command: String,
}

/// All apps of the menu, by name.
pub fn installed() -> Vec<gio::AppInfo> {
    let mut apps: Vec<gio::AppInfo> = gio::AppInfo::all()
        .into_iter()
        .filter(|app| app.should_show())
        .collect();
    apps.sort_by_key(|app| app.name().to_lowercase());
    apps
}

pub fn read() -> Vec<Entry> {
    let text = store::read();
    let entries = text.lines().filter_map(|line| {
        let (on, command) = parse(line)?;
        Some(Entry {
            line: line.to_owned(),
            on,
            command: command.to_owned(),
        })
    });
    entries.collect()
}

impl Entry {
    pub fn program(&self) -> &str {
        program(&self.command)
    }

    /// The one that this starts, of all installed apps.
    pub fn app<'a>(&self, apps: &'a [gio::AppInfo]) -> Option<&'a gio::AppInfo> {
        apps.iter()
            .filter(|app| program_of(app).as_deref() == Some(self.program()))
            .max_by_key(|app| app.should_show())
    }

    pub fn switch(&self, on: bool) -> Result<(), String> {
        self.replace(Some(&line_of(on, &self.command)))
    }

    pub fn remove(&self) -> Result<(), String> {
        self.replace(None)
    }

    fn replace(&self, new: Option<&str>) -> Result<(), String> {
        store::write(&replaced(&store::read(), &self.line, new))
    }
}

pub fn add(app: &gio::AppInfo) -> Result<(), String> {
    let command = command(app).ok_or("This app does not say how to start it")?;
    let line = line_of(true, &command);
    let text = store::read();
    if text.lines().any(|old| old == line) {
        return Err("This app is in the list already".into());
    }
    store::write(&format!("{}\n{line}\n", text.trim_end()))
}

/// Whether it is switched on, and its command.
fn parse(line: &str) -> Option<(bool, &str)> {
    match line.strip_prefix(OFF) {
        Some(rest) => Some((false, rest.strip_prefix(EXEC)?)),
        None => Some((true, line.strip_prefix(EXEC)?)),
    }
}

fn line_of(on: bool, command: &str) -> String {
    format!("{}{EXEC}{command}", if on { "" } else { OFF })
}

fn replaced(text: &str, old: &str, new: Option<&str>) -> String {
    let lines = text.lines();
    let lines = lines.filter_map(|line| if line == old { new } else { Some(line) });
    lines.map(|line| format!("{line}\n")).collect()
}

/// Skips "env" and its variables.
fn program(command: &str) -> &str {
    let mut words = command.split_whitespace();
    let word = words.find(|word| *word != "env" && !word.contains('='));
    let word = word.unwrap_or(command).trim_matches('"');
    word.rsplit('/').next().unwrap_or(word)
}

fn program_of(app: &gio::AppInfo) -> Option<String> {
    let command = app.commandline()?;
    Some(program(command.to_str()?).to_owned())
}

fn command(app: &gio::AppInfo) -> Option<String> {
    let id = app.id()?;
    let line = app.commandline()?.to_str()?.to_owned();
    Some(
        simple(&line).unwrap_or_else(|| format!("gtk4-launch {}", id.trim_end_matches(".desktop"))),
    )
}

/// Without the places for files. `None` when sway would read it otherwise.
fn simple(line: &str) -> Option<String> {
    if line.contains([';', ',', '$', '\'', '"', '`', '\\', '~']) {
        return None;
    }
    let words = line.split_whitespace();
    let words: Vec<&str> = words.filter(|word| !word.starts_with('%')).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[cfg(test)]
mod tests;
