//! What the tables show of any row, and the row of a process.

use std::time::Duration;

use kit_ui::{Icon, Item, Row, Section as Heading};

use crate::models::process::Process;
use crate::models::row::{Data, Section};
use crate::services::apps;

/// How long something may take to end before it counts as stuck.
const PATIENCE: Duration = Duration::from_secs(3);

impl Item for Data {
    fn name(&self) -> &str {
        &self.name
    }

    /// Also tells apart the many processes of a browser.
    fn hint(&self) -> &str {
        &self.command
    }

    fn id(&self) -> Option<String> {
        self.pid.map(|pid| pid.to_string())
    }

    /// Apps and startup commands have one.
    fn icon(&self) -> Icon<'_> {
        let shown = match self.section {
            Section::App | Section::Background => self.pid.is_none(),
            Section::Startup => true,
            Section::Session | Section::System => false,
        };
        match &self.icon {
            _ if !shown => Icon::Hidden,
            Some(icon) => Icon::Known(icon),
            None => Icon::Unknown,
        }
    }

    fn count(&self) -> Option<usize> {
        let members = self.members.len();
        (self.pid.is_none() && members > 1).then_some(members)
    }

    fn has_children(&self) -> bool {
        self.pid.is_none()
    }

    /// Nobody can end the hundreds of the kernel, so they are not listed.
    fn opens(&self) -> bool {
        self.count().is_some() && !self.roots.is_empty()
    }

    fn section(&self) -> Heading {
        Heading {
            rank: self.section as u8,
            title: self.section.title(),
        }
    }
}

/// It was asked to end, had its time, and is still here.
pub fn resists(row: &Row) -> bool {
    row.since_mark().is_some_and(|time| time > PATIENCE)
}

pub fn of_process(process: &Process) -> Data {
    Data {
        name: process.name.clone(),
        cpu: process.cpu,
        memory: process.memory,
        disk: process.disk,
        gpu: process.gpu,
        threads: process.threads,
        pid: Some(process.id.pid),
        user: process.user.clone(),
        state: match process.state {
            'R' => "Running",
            'D' => "Waiting for disk",
            'T' | 't' => "Stopped",
            'Z' => "Ended",
            'I' => "Idle",
            _ => "Sleeping",
        },
        command: match process.command.is_empty() {
            true => format!("[{}]", process.name),
            false => process.command.clone(),
        },
        roots: vec![process.id],
        members: vec![process.id],
        protected: protection(process),
        ..Data::default()
    }
}

/// Why it cannot be ended.
pub fn protection(process: &Process) -> Option<String> {
    if process.kernel {
        Some("Part of the Linux kernel".into())
    } else if process.uid != rustix::process::getuid().as_raw() {
        Some(format!("Belongs to {}", process.user))
    } else if apps::holds_session(&process.name) {
        Some("Holds your session; log out instead".into())
    } else {
        None
    }
}
