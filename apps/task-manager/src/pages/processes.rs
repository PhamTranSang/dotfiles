//! The page Processes: the apps, and below each its processes.

use std::collections::HashMap;

use gtk::gio;
use kit_ui::{List, Table, TableStyle};

use super::columns::{CPU, DISK, GPU, MEMORY};
use super::rows::{of_process, protection};
use crate::models::process::{App, Id, Process};
use crate::models::row::{Data, Section};

pub fn table(store: &gio::ListStore) -> Table<Data> {
    let style = TableStyle {
        tree: true,
        sections: true,
        width: 0,
        first: "CPU",
        order: gtk::SortType::Descending,
    };
    Table::new(store, style, [CPU, MEMORY, DISK, GPU])
}

/// The rows of the apps, and below each those of its processes.
#[derive(Default)]
pub struct AppRows {
    pub apps: List<String, Data>,
    processes: HashMap<String, List<Id, Data>>,
}

impl AppRows {
    pub fn update(&mut self, apps: &[App], processes: &[Process]) {
        let of = |app: &App| -> Vec<&Process> {
            let members = app.members.iter();
            members.map(|&index| &processes[index]).collect()
        };
        let rows = apps.iter();
        let rows = rows.map(|app| (app.key.clone(), of_app(app, &of(app))));
        self.apps.update(rows.collect());
        self.processes.retain(|key, _| self.apps.row(key).is_some());
        for app in apps {
            let Some(row) = self.apps.row(&app.key) else {
                continue;
            };
            let Some(store) = row.children() else {
                continue;
            };
            let section = row.data::<Data>().section;
            let members = match app.roots.is_empty() {
                true => Vec::new(),
                false => of(app),
            };
            let rows = members.into_iter().map(|process| {
                let data = Data {
                    section,
                    ..of_process(process)
                };
                (process.id, data)
            });
            let list = self.processes.entry(app.key.clone());
            let list = list.or_insert_with(|| List::of(store));
            list.update(rows.collect());
        }
    }
}

fn of_app(app: &App, members: &[&Process]) -> Data {
    let root = members
        .iter()
        .find(|process| app.roots.contains(&process.id));
    Data {
        name: app.name.clone(),
        icon: app.icon.clone(),
        section: match app.has_window {
            true => Section::App,
            false => Section::Background,
        },
        cpu: members.iter().map(|process| process.cpu).sum(),
        memory: members.iter().map(|process| process.memory).sum(),
        disk: members
            .iter()
            .filter_map(|process| process.disk)
            .reduce(|sum, next| sum + next),
        gpu: members
            .iter()
            .filter_map(|process| process.gpu)
            .reduce(|sum, next| sum + next)
            .map(|sum| sum.min(100.0)),
        threads: members.iter().map(|process| process.threads).sum(),
        command: root.map_or_else(String::new, |process| process.command.clone()),
        roots: app.roots.clone(),
        members: members.iter().map(|process| process.id).collect(),
        protected: match members.first() {
            Some(process) if app.roots.is_empty() => protection(process),
            _ => members
                .iter()
                .filter(|process| app.roots.contains(&process.id))
                .find_map(|process| protection(process)),
        },
        ..Data::default()
    }
}
