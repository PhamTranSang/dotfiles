//! New numbers every second, and where they show.

use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use desktop::sway;
use gtk::prelude::{ListModelExt, ListModelExtManual};
use gtk::{gio, glib};
use kit_ui::Row;

use super::Window;
use crate::format;
use crate::models::machine::Machine;
use crate::models::process::{App, Process};
use crate::models::row::Data;
use crate::pages::details;
use crate::services::sample::Sampler;
use crate::services::{apps, startup};

struct Sample {
    machine: Machine,
    processes: Vec<Process>,
    apps: Vec<App>,
}

impl Window {
    /// Brings the open table up to date; the others wait until they are shown.
    pub(super) fn show_processes(&self) {
        let processes = self.processes.borrow();
        if self.shell.shows("Processes") {
            let apps = self.apps.borrow();
            self.app_rows.borrow_mut().update(&apps, &processes);
        } else if self.shell.shows("Details") {
            // The app list sums up the many threads of the kernel in one row.
            let programs = processes.iter().filter(|process| !process.kernel);
            details::update(&mut self.process_rows.borrow_mut(), programs);
        }
    }

    pub(super) fn show_starts(&self) {
        let (starts, processes) = (self.starts.borrow(), self.processes.borrow());
        let rows = starts.iter().map(|start| {
            let data = startup::row(start, &processes, &self.entries);
            (format!("{} {}", start.source, start.command), data)
        });
        self.start_rows.borrow_mut().update(rows.collect());
    }

    pub(super) fn show_status(&self) {
        if let Some(message) = &*self.message.borrow() {
            self.status.set_label(message);
            return;
        }
        if self.shell.shows("Services") {
            let rows = self.service_rows.borrow();
            let count = |state: &str| {
                let rows = rows.store.iter::<Row>().flatten();
                rows.filter(|row| row.data::<Data>().state == state).count()
            };
            self.status.set_label(&format!(
                "{} services \u{b7} {} running, {} failed",
                rows.store.n_items(),
                count("Running"),
                count("Failed")
            ));
            return;
        }
        if self.shell.shows("Startup apps") {
            self.status
                .set_label("What Sway starts at login. Turn apps on and off in Settings.");
            return;
        }
        let list = self.apps.borrow();
        let apps = list.iter().filter(|app| app.has_window).count();
        let others = list.len() - apps;
        let processes = self.processes.borrow();
        let processes = processes.iter().filter(|process| !process.kernel).count();
        let app = if apps == 1 { "app" } else { "apps" };
        self.status.set_label(&format!(
            "{apps} {app}, {others} in the background \u{b7} {processes} processes"
        ));
    }

    fn update(self: &Rc<Self>, sample: Sample) {
        let Sample {
            machine,
            processes,
            apps,
        } = sample;
        let memory = machine.memory;
        let used = memory.total.saturating_sub(memory.available) as f64;
        let share = used / memory.total.max(1) as f64;
        let values = [
            (machine.cpu / 100.0, format!("{:.0}%", machine.cpu)),
            (share, format!("{} used", format::bytes(used))),
            (
                machine.disk_busy / 100.0,
                format::rate(machine.disk.input + machine.disk.output),
            ),
        ];
        for (meter, (part, text)) in self.meters.iter().zip(values) {
            meter.show(part, &text);
        }
        self.uptime
            .set_label(&format!("Up {}", format::duration(machine.uptime)));
        self.performance.update(&machine, &processes);
        self.processes.replace(processes);
        self.apps.replace(apps);
        self.show_processes();
        if self.shell.shows("Startup apps") {
            self.show_starts();
        }
        self.follow_services();
        if let Some(table) = self.table() {
            table.refresh();
        }
        self.show_selection();
        self.show_status();
    }
}

/// Brings new numbers every second while the window is open.
pub(super) async fn follow(window: Weak<Window>) {
    let Some(entries) = window.upgrade().map(|window| window.entries.clone()) else {
        return;
    };
    let Ok(mut sampler) = gio::spawn_blocking(Sampler::new).await else {
        return;
    };
    // The first rates need a moment to compare with.
    let mut pause = Duration::from_millis(250);
    loop {
        glib::timeout_future(pause).await;
        pause = Duration::from_secs(1);
        let entries = entries.clone();
        let work = gio::spawn_blocking(move || {
            let (machine, processes) = sampler.sample();
            let windows: HashMap<i32, String> = sway::windows();
            let apps = apps::group(&processes, &windows, &entries);
            let sample = Sample {
                machine,
                processes,
                apps,
            };
            (sampler, sample)
        });
        let Ok((back, sample)) = work.await else {
            return;
        };
        sampler = back;
        let Some(window) = window.upgrade() else {
            return;
        };
        if !window.pressed.get() {
            window.update(sample);
        }
    }
}
