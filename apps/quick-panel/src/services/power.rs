//! What the power menu can do.

use std::os::unix::process::CommandExt;
use std::process::Command;

use gtk::gio;

pub struct Action {
    pub name: &'static str,
    pub icon: &'static str,
    pub text: &'static str,
    pub key: char,
    /// Run by `sh`, after the menu has closed.
    command: &'static str,
}

pub const ACTIONS: [Action; 6] = [
    Action {
        name: "lock",
        icon: "\u{f033e}",
        text: "Lock",
        key: 'l',
        command: "exec ~/.config/sway/scripts/fun-lock",
    },
    Action {
        name: "logout",
        icon: "\u{f0343}",
        text: "Log out",
        key: 'e',
        command: "exec swaymsg exit",
    },
    Action {
        name: "suspend",
        icon: "\u{f0594}",
        text: "Suspend",
        key: 'u',
        command: "exec systemctl suspend",
    },
    Action {
        name: "hibernate",
        icon: "\u{f0717}",
        text: "Hibernate",
        key: 'h',
        command: "exec systemctl hibernate",
    },
    Action {
        name: "restart",
        icon: "\u{f0709}",
        text: "Restart",
        key: 'r',
        command: "exec systemctl reboot",
    },
    Action {
        name: "shutdown",
        icon: "\u{f0425}",
        text: "Shut down",
        key: 's',
        command: "exec systemctl poweroff",
    },
];

/// Call this when the menu has closed.
pub fn act(action: &Action) {
    // Its own process group, so the lock screen outlives this process.
    let child = Command::new("sh")
        .args(["-c", action.command])
        .process_group(0)
        .spawn();
    if let Err(error) = child {
        eprintln!("quick-panel: cannot {}: {error}", action.name);
    }
}

/// All that work on this machine.
pub fn actions() -> Vec<&'static Action> {
    let can_hibernate = can_hibernate();
    ACTIONS
        .iter()
        .filter(|action| action.name != "hibernate" || can_hibernate)
        .collect()
}

/// Hibernation needs swap and a resume device; logind knows if it can work.
fn can_hibernate() -> bool {
    let reply = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            "CanHibernate",
            None,
            None,
            gio::DBusCallFlags::NONE,
            500,
            gio::Cancellable::NONE,
        )
    });
    reply
        .ok()
        .and_then(|reply| reply.get::<(String,)>())
        .is_some_and(|(answer,)| answer == "yes" || answer == "challenge")
}
