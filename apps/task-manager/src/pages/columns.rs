//! The columns that more than one table has: what they show and how they sort.

use kit_ui::Column as AnyColumn;

use crate::format;
use crate::models::row::Data;

pub type Column = AnyColumn<Data>;

pub fn cold(_: &Data) -> usize {
    0
}

fn level(value: f64, steps: [f64; 4]) -> usize {
    steps.iter().take_while(|&&step| value >= step).count()
}

/// As exact as it is shown. Otherwise rows that look the same would change places
/// every second, and each move draws them again.
fn shown(percent: f64) -> i64 {
    (percent * 10.0).round() as i64
}

pub const CPU: Column = Column {
    title: "CPU",
    width: 84,
    number: true,
    text: |data| format::percent(data.cpu),
    heat: |data| level(data.cpu, [0.5, 3.0, 10.0, 30.0]),
    compare: |a, b| shown(a.cpu).cmp(&shown(b.cpu)),
};

pub const MEMORY: Column = Column {
    title: "Memory",
    width: 96,
    number: true,
    text: |data| format::bytes(data.memory as f64),
    heat: |data| {
        level(
            data.memory as f64 / 1048576.0,
            [100.0, 500.0, 1500.0, 4000.0],
        )
    },
    compare: |a, b| a.memory.cmp(&b.memory),
};

pub const DISK: Column = Column {
    title: "Disk",
    width: 96,
    number: true,
    text: |data| data.disk.map_or_else(|| "\u{2013}".into(), format::rate),
    heat: |data| {
        level(
            data.disk.unwrap_or(0.0) / 1048576.0,
            [0.1, 1.0, 10.0, 100.0],
        )
    },
    compare: |a, b| {
        let value = |data: &Data| data.disk.unwrap_or(-1.0);
        value(a).total_cmp(&value(b))
    },
};

pub const GPU: Column = Column {
    title: "GPU",
    width: 84,
    number: true,
    text: |data| data.gpu.map_or_else(|| "\u{2013}".into(), format::percent),
    heat: |data| level(data.gpu.unwrap_or(0.0), [0.5, 3.0, 10.0, 30.0]),
    compare: |a, b| {
        let value = |data: &Data| shown(data.gpu.unwrap_or(-1.0));
        value(a).cmp(&value(b))
    },
};

pub const PID: Column = Column {
    title: "PID",
    width: 72,
    number: true,
    text: |data| data.pid.map_or_else(String::new, |pid| pid.to_string()),
    heat: cold,
    compare: |a, b| a.pid.cmp(&b.pid),
};

pub const COMMAND: Column = Column {
    title: "Command",
    width: 0,
    number: false,
    text: |data| data.command.clone(),
    heat: cold,
    compare: |a, b| a.command.cmp(&b.command),
};

/// What does not run uses none.
pub const USED: Column = Column {
    text: |data| match data.memory {
        0 => "\u{2013}".into(),
        bytes => format::bytes(bytes as f64),
    },
    ..MEMORY
};
