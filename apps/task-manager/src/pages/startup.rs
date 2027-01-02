//! The page Startup apps: what Sway starts at login.

use gtk::gio;
use kit_ui::{Table, TableStyle};

use super::columns::{COMMAND, Column, USED, cold};
use crate::models::row::Data;

pub fn table(store: &gio::ListStore) -> Table<Data> {
    let style = TableStyle {
        tree: false,
        sections: false,
        width: 190,
        first: "Status",
        order: gtk::SortType::Descending,
    };
    Table::new(store, style, STARTUP)
}

const STARTUP: [Column; 5] = [
    Column {
        title: "Status",
        width: 92,
        number: false,
        text: |data| data.state.into(),
        heat: cold,
        compare: |a, b| a.state.cmp(b.state),
    },
    USED,
    Column {
        title: "Starts at",
        width: 106,
        number: false,
        text: |data| data.starts.into(),
        heat: cold,
        compare: |a, b| a.starts.cmp(b.starts),
    },
    Column {
        title: "Set in",
        width: 160,
        number: false,
        text: |data| data.source.clone(),
        heat: cold,
        compare: |a, b| a.source.cmp(&b.source),
    },
    COMMAND,
];
