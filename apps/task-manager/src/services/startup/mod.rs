//! What sway starts at login, read from its config, see sway(5).

use std::path::{Path, PathBuf};

use crate::models::process::{Entry, Process};
use crate::models::row::{Data, Section};
use crate::models::startup::Start;
use crate::services::apps;

/// Follows the includes of the config.
pub fn list(config: &Path) -> Vec<Start> {
    let mut reader = Reader::default();
    reader.read(config);
    reader.starts
}

#[derive(Default)]
struct Reader {
    starts: Vec<Start>,
    variables: Vec<(String, String)>,
    files: Vec<PathBuf>,
}

impl Reader {
    fn read(&mut self, path: &Path) {
        // Sway, too, reads a file only once.
        if self.files.iter().any(|known| known == path) {
            return;
        }
        self.files.push(path.to_owned());
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        self.parse(&text, path);
    }

    fn parse(&mut self, text: &str, path: &Path) {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let mut lines = text.lines().enumerate();
        while let Some((index, line)) = lines.next() {
            let mut line = line.trim().to_owned();
            if line.starts_with('#') {
                continue;
            }
            while line.ends_with('\\') {
                line.pop();
                let Some((_, next)) = lines.next() else {
                    break;
                };
                line.truncate(line.trim_end().len());
                line.push(' ');
                line.push_str(next.trim());
            }
            let Some((word, rest)) = line.split_once(char::is_whitespace) else {
                continue;
            };
            let rest = rest.trim();
            match word {
                "set" => {
                    if let Some((name, value)) = rest.split_once(char::is_whitespace) {
                        let value = self.expand(value.trim());
                        self.variables.retain(|(known, _)| known != name);
                        self.variables.push((name.to_owned(), value));
                        // So that $term does not replace a part of $terminal.
                        self.variables
                            .sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
                    }
                }
                "include" => {
                    let wanted = self.expand(rest);
                    for path in find_files(&wanted, path.parent().unwrap_or(Path::new("/"))) {
                        self.read(&path);
                    }
                }
                "exec" | "exec_always" | "swaybar_command" => {
                    let command = rest.trim_start_matches("--no-startup-id").trim();
                    let command = self.expand(command);
                    self.starts.push(Start {
                        program: program(&command),
                        command,
                        source: format!("{file}:{}", index + 1),
                        always: word != "exec",
                    });
                }
                _ => {}
            }
        }
    }

    fn expand(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (name, value) in &self.variables {
            text = text.replace(name, value);
        }
        text
    }
}

/// With `~` and one `*` in the file name, in order.
fn find_files(wanted: &str, base: &Path) -> Vec<PathBuf> {
    let path = match wanted.strip_prefix("~/") {
        Some(rest) => gtk::glib::home_dir().join(rest),
        None => base.join(wanted),
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let Some((start, end)) = name.split_once('*') else {
        return vec![path];
    };
    let Some(files) = path.parent().and_then(|path| path.read_dir().ok()) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = files
        .flatten()
        .filter(|file| {
            let name = file.file_name();
            let name = name.to_string_lossy();
            let fits = name.len() >= start.len() + end.len();
            fits && name.starts_with(start) && name.ends_with(end) && !name.starts_with('.')
        })
        .map(|file| file.path())
        .collect();
    files.sort();
    files
}

fn base(word: &str) -> &str {
    let word = word.trim_matches(['"', '\'']);
    word.rsplit('/').next().unwrap_or(word)
}

/// Skips what only prepares the program.
fn program(command: &str) -> String {
    let last = command.rsplit("&&").next().unwrap_or(command);
    let word = last.split_whitespace().find(|word| {
        !word.starts_with('-') && !word.contains('=') && !matches!(*word, "env" | "exec")
    });
    base(word.unwrap_or(command)).to_owned()
}

pub fn row(start: &Start, processes: &[Process], entries: &[Entry]) -> Data {
    let own = rustix::process::getuid().as_raw();
    let running: Vec<&Process> = processes
        .iter()
        .filter(|process| process.uid == own && runs(process, start))
        .collect();
    let entry = apps::find(entries, &start.program, &start.program, None);
    Data {
        name: entry.map_or_else(|| start.program.clone(), |entry| entry.name.clone()),
        icon: entry.and_then(|entry| entry.icon.clone()),
        section: Section::Startup,
        // It may have done its work or have failed; sway does not know.
        state: if running.is_empty() {
            "Ended"
        } else {
            "Running"
        },
        memory: running.iter().map(|process| process.memory).sum(),
        starts: match start.always {
            true => "Login, reload",
            false => "Login",
        },
        source: start.source.clone(),
        command: start.command.clone(),
        ..Data::default()
    }
}

/// A script shows up as the second word, after its shell. The arguments tell
/// apart two commands of the same program, as far as the shell keeps them.
fn runs(process: &Process, start: &Start) -> bool {
    let of_shell =
        |word: &&str| !word.contains(['\'', '"', '~', '$', '|', '&', ';', '<', '>', '*']);
    let last = start.command.rsplit("&&").next().unwrap_or_default();
    let wanted = last
        .split_whitespace()
        .skip_while(|word| base(word) != start.program)
        .skip(1)
        .take_while(of_shell);
    let words: Vec<&str> = process.command.split_whitespace().collect();
    let place = words
        .iter()
        .take(2)
        .position(|word| base(word) == start.program);
    place.is_some_and(|place| {
        let mut given = words[place + 1..].iter();
        wanted.into_iter().all(|word| given.next() == Some(&word))
    })
}

#[cfg(test)]
mod tests;
