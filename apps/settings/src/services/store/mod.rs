//! The file `settings.conf` beside the config of sway, which includes it.
//!
//! Each setting is one line. Others, such as those of a monitor that is not
//! connected now, stay as they are.

use std::fs;
use std::path::PathBuf;

const HEADER: &str = "# Written by the app Settings, and read by sway/config. Changes by hand are\n\
                      # fine, as long as each setting stays on one line.\n";

pub fn directory() -> PathBuf {
    let config = desktop::sway::config();
    let directory = config.and_then(|config| config.parent().map(Into::into));
    directory.unwrap_or_else(|| gtk::glib::user_config_dir().join("sway"))
}

fn path() -> PathBuf {
    directory().join("settings.conf")
}

pub fn read() -> String {
    fs::read_to_string(path()).unwrap_or_else(|_| HEADER.to_owned())
}

/// What follows `key` on its line.
pub fn get(key: &str) -> Option<String> {
    value(&read(), key)
}

/// Writes `key value`, or removes the line.
pub fn set(key: &str, value: Option<&str>) -> Result<(), String> {
    write(&changed(&read(), key, value))
}

/// Never leaves half a file behind.
pub fn write(text: &str) -> Result<(), String> {
    write_file("settings.conf", text)
}

/// A file beside the settings.
pub fn write_file(name: &str, text: &str) -> Result<(), String> {
    let path = directory().join(name);
    let new = directory().join(format!("{name}.new"));
    fs::write(&new, text)
        .and_then(|()| fs::rename(&new, &path))
        .map_err(|error| format!("Cannot save the settings: {error}"))
}

fn rest<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.trim_start().strip_prefix(key)?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

fn value(text: &str, key: &str) -> Option<String> {
    text.lines()
        .rev()
        .find_map(|line| rest(line, key))
        .map(Into::into)
}

fn changed(text: &str, key: &str, value: Option<&str>) -> String {
    let mut line = value.map(|value| format!("{key} {value}"));
    let mut lines: Vec<String> = Vec::new();
    for old in text.lines() {
        if rest(old, key).is_none() {
            lines.push(old.to_owned());
        } else if let Some(line) = line.take() {
            lines.push(line);
        }
    }
    lines.extend(line);
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests;
