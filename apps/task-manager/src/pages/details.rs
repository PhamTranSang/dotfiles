//! The page Details: every process in one list.

use gtk::gio;
use kit_ui::{List, Table, TableStyle};

use super::columns::{COMMAND, CPU, Column, DISK, MEMORY, PID, cold};
use super::rows::of_process;
use crate::models::process::{Id, Process};
use crate::models::row::Data;

pub fn table(store: &gio::ListStore) -> Table<Data> {
    let style = TableStyle {
        tree: false,
        sections: false,
        width: 170,
        first: "CPU",
        order: gtk::SortType::Descending,
    };
    Table::new(store, style, DETAILS)
}

pub fn update<'a>(list: &mut List<Id, Data>, processes: impl Iterator<Item = &'a Process>) {
    let rows = processes.map(|process| (process.id, of_process(process)));
    list.update(rows.collect());
}

const DETAILS: [Column; 8] = [
    PID,
    Column {
        title: "User",
        width: 74,
        number: false,
        text: |data| data.user.clone(),
        heat: cold,
        compare: |a, b| a.user.cmp(&b.user),
    },
    Column {
        title: "Status",
        width: 92,
        number: false,
        text: |data| data.state.into(),
        heat: cold,
        compare: |a, b| a.state.cmp(b.state),
    },
    CPU,
    MEMORY,
    DISK,
    Column {
        title: "Threads",
        width: 76,
        number: true,
        text: |data| data.threads.to_string(),
        heat: cold,
        compare: |a, b| a.threads.cmp(&b.threads),
    },
    COMMAND,
];
