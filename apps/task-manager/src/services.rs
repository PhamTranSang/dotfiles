//! Lists, starts and stops the services of systemd through systemctl(1).

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::process::{Command, Stdio};

use crate::row::{Data, Section};

/// Two of them can have the same name, one in each section.
pub type Key = (Section, String);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Start,
    Stop,
    Restart,
}

impl Action {
    fn verb(self) -> &'static str {
        match self {
            Action::Start => "start",
            Action::Stop => "stop",
            Action::Restart => "restart",
        }
    }

    /// As in "Stopping docker".
    pub fn doing(self) -> &'static str {
        match self {
            Action::Start => "Starting",
            Action::Stop => "Stopping",
            Action::Restart => "Restarting",
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub enum Outcome {
    /// With a remark of systemd, if any.
    Done(Option<String>),
    NeedsPassword,
    WrongPassword,
    Failed(String),
}

const PROPERTIES: &str = "--property=Id,Description,LoadState,ActiveState,SubState,\
                          MainPID,MemoryCurrent,UnitFileState,CanStart,CanStop";

/// All services seen so far. systemd forgets a service that is stopped, but
/// it must stay in the list to be started again.
#[derive(Default)]
pub struct Services {
    known: HashMap<Key, Data>,
}

impl Services {
    /// Of the session and of the system. Takes a moment, above all at first.
    pub fn list(&mut self) -> Vec<(Key, Data)> {
        let first = self.known.is_empty();
        let mut loaded = Vec::new();
        for section in [Section::Session, Section::System] {
            if first {
                let files = ask(
                    section,
                    &["list-unit-files", "--type=service", "--output=json"],
                );
                let names = installed(&files);
                let mut arguments = vec!["show", PROPERTIES, "--"];
                arguments.extend(names.iter().map(String::as_str));
                if !names.is_empty() {
                    self.known.extend(parse(section, &ask(section, &arguments)));
                }
            }
            let text = ask(
                section,
                &["show", "--type=service", "--all", PROPERTIES, "*"],
            );
            loaded.extend(parse(section, &text));
        }
        self.merge(loaded);
        let mut services: Vec<(Key, Data)> = self
            .known
            .iter()
            .map(|(key, data)| (key.clone(), data.clone()))
            .collect();
        services.sort_by_cached_key(|(_, data)| data.name.to_lowercase());
        services
    }

    fn merge(&mut self, loaded: Vec<(Key, Data)>) {
        let now: HashSet<Key> = loaded.iter().map(|(key, _)| key.clone()).collect();
        // Nothing can start a transient one again.
        self.known
            .retain(|key, data| now.contains(key) || data.starts != TRANSIENT);
        for (key, data) in &mut self.known {
            if !now.contains(key) && is_up(data.state) {
                data.state = "Stopped";
                data.pid = None;
                data.memory = 0;
                data.protected = None;
            }
        }
        self.known.extend(loaded);
    }
}

const TRANSIENT: &str = "Once";

fn systemctl(section: Section) -> Command {
    let mut command = Command::new("systemctl");
    if section == Section::Session {
        command.arg("--user");
    }
    command.env("LC_ALL", "C").stdin(Stdio::null());
    command
}

fn ask(section: Section, arguments: &[&str]) -> String {
    let output = systemctl(section).args(arguments).output();
    output.map_or_else(
        |_| String::new(),
        |output| String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// Blocks of "Property=value" lines with an empty line between two services.
fn parse(section: Section, text: &str) -> Vec<(Key, Data)> {
    text.split("\n\n")
        .filter_map(|block| {
            let get = |name: &str| {
                block
                    .lines()
                    .filter_map(|line| line.split_once('='))
                    .find(|(key, _)| *key == name)
                    .map_or("", |(_, value)| value)
            };
            let name = get("Id").strip_suffix(".service")?;
            // Others mention it, but it is not installed.
            if get("LoadState") == "not-found" {
                return None;
            }
            let state = state(get("ActiveState"), get("SubState"));
            let protected = if is_up(state) {
                holds_session(name)
                    .then(|| "Holds your session; log out instead".to_owned())
                    .or_else(|| {
                        (get("CanStop") == "no")
                            .then(|| "systemd does not let it be stopped".into())
                    })
            } else if get("LoadState") == "masked" {
                Some("Blocked with \"systemctl mask\"".into())
            } else {
                (get("CanStart") == "no").then(|| "systemd starts it when it is needed".into())
            };
            let data = Data {
                name: name.to_owned(),
                section,
                command: get("Description").to_owned(),
                state,
                starts: starts(get("UnitFileState")),
                pid: get("MainPID").parse().ok().filter(|&pid| pid > 0),
                memory: get("MemoryCurrent").parse().unwrap_or(0),
                protected,
                ..Data::default()
            };
            Some(((section, name.to_owned()), data))
        })
        .collect()
}

/// The names of what can be started. Others are templates, which need the part
/// after the @, or second names.
fn installed(text: &str) -> Vec<String> {
    let files: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let files = files.as_array().into_iter().flatten();
    files
        .filter(|file| file["state"] != "alias")
        .filter_map(|file| file["unit_file"].as_str())
        .filter(|name| !name.contains("@."))
        .map(Into::into)
        .collect()
}

fn state(active: &str, sub: &str) -> &'static str {
    match (active, sub) {
        ("active", "running") => "Running",
        ("active", "exited") => "Done",
        ("active" | "reloading" | "refreshing", _) => "Active",
        ("activating", "auto-restart") => "Restarting",
        ("activating", _) => "Starting",
        ("deactivating", _) => "Stopping",
        ("failed", _) => "Failed",
        _ => "Stopped",
    }
}

/// The order of the table: what needs a look comes first.
pub fn rank(state: &str) -> usize {
    const ORDER: [&str; 7] = [
        "Failed",
        "Restarting",
        "Starting",
        "Stopping",
        "Running",
        "Active",
        "Done",
    ];
    let place = ORDER.iter().position(|&known| known == state);
    place.unwrap_or(ORDER.len())
}

/// Whether stopping it makes sense.
pub fn is_up(state: &str) -> bool {
    !matches!(state, "Stopped" | "Failed")
}

fn starts(file: &str) -> &'static str {
    match file {
        "enabled" | "enabled-runtime" => "Automatic",
        "disabled" => "Manual",
        "masked" | "masked-runtime" => "Blocked",
        "transient" => TRANSIENT,
        "" => "\u{2013}",
        _ => "When needed",
    }
}

fn holds_session(name: &str) -> bool {
    name.starts_with("user@")
        || name.starts_with("user-runtime-dir@")
        || matches!(
            name,
            "greetd" | "lightdm" | "dbus-broker" | "dbus" | "systemd-logind" | "seatd"
        )
}

/// Runs until systemd is done. First without a password, which is enough for
/// the session and for a few minutes after the last password.
pub fn run(section: Section, name: &str, action: Action, password: Option<&str>) -> Outcome {
    let unit = format!("{name}.service");
    let arguments = [action.verb(), "--", &unit];
    if let Some(password) = password {
        let mut sudo = Command::new("sudo");
        sudo.args(["-S", "-p", "", "systemctl"]).args(arguments);
        return judge(finish(sudo, Some(password)));
    }
    let mut direct = systemctl(section);
    direct.args(arguments);
    let (done, text) = finish(direct, None);
    if done || section == Section::Session || !text.contains("interactive authentication") {
        return judge((done, text));
    }
    let mut sudo = Command::new("sudo");
    sudo.args(["-n", "systemctl"]).args(arguments);
    judge(finish(sudo, None))
}

/// Whether it worked, and its messages.
fn finish(mut command: Command, input: Option<&str>) -> (bool, String) {
    let child = command
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let output = child.and_then(|mut child| {
        // Closes it, too: sudo then does not wait for a second try.
        if let Some(mut stdin) = child.stdin.take()
            && let Some(input) = input
        {
            // It may not need the password and be gone already.
            let _ = writeln!(stdin, "{input}");
        }
        child.wait_with_output()
    });
    match output {
        Ok(output) => (
            output.status.success(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(error) => (
            false,
            format!("{}: {error}", command.get_program().display()),
        ),
    }
}

fn judge((done, text): (bool, String)) -> Outcome {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    if done {
        Outcome::Done(line.map(Into::into))
    } else if text.contains("incorrect password attempt") {
        Outcome::WrongPassword
    } else if text.contains("a password is required") {
        Outcome::NeedsPassword
    } else {
        Outcome::Failed(line.unwrap_or("systemctl failed").into())
    }
}

#[cfg(test)]
mod tests {
    use super::{Data, Outcome, Section, Services, TRANSIENT, installed, judge, parse};

    #[test]
    fn reads_services() {
        let text = "Id=docker.service\nDescription=Docker = Engine\nLoadState=loaded\n\
                    ActiveState=active\nSubState=running\nMainPID=42\nMemoryCurrent=2048\n\
                    UnitFileState=enabled\nCanStart=yes\nCanStop=yes\n\n\
                    Id=gone.service\nLoadState=not-found\n\n\
                    Id=greetd.service\nLoadState=loaded\nActiveState=active\nSubState=running\n\n\
                    Id=backup.service\nLoadState=loaded\nActiveState=failed\nSubState=failed\n\
                    MainPID=0\nMemoryCurrent=[not set]\nUnitFileState=static\n";
        let found = parse(Section::System, text);
        let names: Vec<&str> = found.iter().map(|(_, data)| data.name.as_str()).collect();
        assert_eq!(names, ["docker", "greetd", "backup"]);
        let docker = &found[0].1;
        assert_eq!(docker.command, "Docker = Engine");
        assert_eq!((docker.pid, docker.memory), (Some(42), 2048));
        assert_eq!((docker.state, docker.starts), ("Running", "Automatic"));
        assert!(docker.protected.is_none());
        assert!(found[1].1.protected.is_some());
        let backup = &found[2].1;
        assert_eq!((backup.pid, backup.memory), (None, 0));
        assert_eq!((backup.state, backup.starts), ("Failed", "When needed"));
    }

    #[test]
    fn finds_what_can_be_started() {
        let text = r#"[{"unit_file":"a.service","state":"disabled","preset":null},
            {"unit_file":"b@.service","state":"disabled","preset":null},
            {"unit_file":"c.service","state":"static","preset":null},
            {"unit_file":"d.service","state":"alias","preset":null}]"#;
        assert_eq!(installed(text), ["a.service", "c.service"]);
        assert!(installed("").is_empty());
    }

    #[test]
    fn remembers_stopped_services() {
        let row = |name: &str, starts| {
            let data = Data {
                name: name.into(),
                state: "Running",
                pid: Some(7),
                starts,
                ..Data::default()
            };
            ((Section::Session, name.to_owned()), data)
        };
        let mut services = Services::default();
        services.merge(vec![row("a", "When needed"), row("b", TRANSIENT)]);
        services.merge(vec![row("c", "Manual")]);
        let of = |name: &str| services.known.get(&(Section::Session, name.to_owned()));
        assert_eq!(
            of("a").map(|data| (data.state, data.pid)),
            Some(("Stopped", None))
        );
        assert!(of("b").is_none());
        assert_eq!(of("c").map(|data| data.state), Some("Running"));
    }

    #[test]
    fn understands_sudo() {
        let of = |text: &str| judge((false, text.into()));
        assert_eq!(of("sudo: a password is required\n"), Outcome::NeedsPassword);
        let wrong = "Sorry, try again.\nsudo: no password was provided\n\
                     sudo: 1 incorrect password attempt\n";
        assert_eq!(of(wrong), Outcome::WrongPassword);
        let failed = "Job for a.service failed.\nSee more.\n";
        assert_eq!(
            of(failed),
            Outcome::Failed("Job for a.service failed.".into())
        );
        assert_eq!(judge((true, String::new())), Outcome::Done(None));
    }
}
