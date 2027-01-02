//! The page Services: what systemd runs.

use gtk::gio;
use kit_ui::{Table, TableStyle};

use super::columns::{COMMAND, Column, PID, USED, cold};
use crate::models::row::Data;
use crate::services::systemd;

pub fn table(store: &gio::ListStore) -> Table<Data> {
    let style = TableStyle {
        tree: false,
        sections: true,
        width: 250,
        first: "Status",
        order: gtk::SortType::Ascending,
    };
    Table::new(store, style, SERVICES)
}

const SERVICES: [Column; 5] = [
    Column {
        title: "Status",
        width: 92,
        number: false,
        text: |data| data.state.into(),
        heat: |data| if data.state == "Failed" { 4 } else { 0 },
        compare: |a, b| systemd::rank(a.state).cmp(&systemd::rank(b.state)),
    },
    Column {
        title: "Starts",
        width: 104,
        number: false,
        text: |data| data.starts.into(),
        heat: cold,
        compare: |a, b| a.starts.cmp(b.starts),
    },
    PID,
    USED,
    Column {
        title: "Description",
        ..COMMAND
    },
];
