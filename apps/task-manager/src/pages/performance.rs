//! The Performance page: each part of the machine, and one of them in large.

use gtk::prelude::Cast;
use kit_ui::{Bars, ChartInfo, ChartList, Reading};

use crate::format;
use crate::models::machine::Machine;
use crate::models::process::Process;
use crate::services::{gpu, sample};

/// The places in the list.
const CPU: usize = 0;
const MEMORY: usize = 1;
const DISK: usize = 2;
const NETWORK: usize = 3;
const GPU: usize = 4;

pub struct Performance {
    pub charts: ChartList,
    cores: Bars,
}

impl Performance {
    pub fn new() -> Self {
        let cores = Bars::new("accent");
        let share = |name, color, about| ChartInfo {
            name,
            color,
            about,
            top: Some(100.0),
            unit: |value| format!("{value:.0}%"),
            extra: None,
        };
        let flow = |name, color, about| ChartInfo {
            top: None,
            unit: format::rate,
            ..share(name, color, about)
        };
        let charts = ChartList::new(&[
            ChartInfo {
                extra: Some(("Each thread", cores.root.clone().upcast())),
                ..share("CPU", "accent", sample::cpu_model())
            },
            share("Memory", "blue", String::new()),
            flow("Disk", "green", sample::disk_model()),
            flow("Network", "purple", sample::network_devices().join(", ")),
            share("GPU", "teal", gpu::model()),
        ]);
        if gpu::card().is_none() {
            charts.hide(GPU);
        }
        Performance { charts, cores }
    }

    pub fn update(&self, machine: &Machine, processes: &[Process]) {
        let memory = machine.memory;
        let used = memory.total.saturating_sub(memory.available) as f64;
        let share = used * 100.0 / memory.total.max(1) as f64;
        let size = |bytes: u64| format::bytes(bytes as f64);
        let gone = || "\u{2013}".to_owned();
        let warmth = machine
            .temperature
            .map(|value| format!("{value:.0} \u{b0}C"));
        let programs = || processes.iter().filter(|process| !process.kernel);
        let threads: u32 = programs().map(|process| process.threads).sum();
        let space = |path| {
            sample::space(path).map_or_else(gone, |(used, all)| {
                format!("{} of {}", size(used), size(all))
            })
        };
        let mut disk = vec![
            ("Read", format::rate(machine.disk.input)),
            ("Write", format::rate(machine.disk.output)),
            ("System", space("/")),
        ];
        // Only when it is a file system of its own.
        if sample::space("/home") != sample::space("/") {
            disk.push(("Home", space("/home")));
        }

        let speed = machine.frequency.map(|value| format!("{value:.2} GHz"));
        let summary = match &warmth {
            Some(warmth) => format!("{:.0}%  {warmth}", machine.cpu),
            None => format!("{:.0}%", machine.cpu),
        };
        self.show(
            CPU,
            &[machine.cpu],
            &format!("{:.0}%", machine.cpu),
            &summary,
            &[
                ("Speed", speed.unwrap_or_else(gone)),
                ("Temperature", warmth.unwrap_or_else(gone)),
                ("Processes", programs().count().to_string()),
                ("Threads", threads.to_string()),
            ],
        );
        self.show(
            MEMORY,
            &[share],
            &format!("{share:.0}%"),
            &format!("{} of {}", format::bytes(used), size(memory.total)),
            &[
                ("In use", format::bytes(used)),
                ("Available", size(memory.available)),
                ("Cached", size(memory.cached)),
                (
                    "Swap",
                    format!(
                        "{} of {}",
                        size(memory.swap_total.saturating_sub(memory.swap_free)),
                        size(memory.swap_total)
                    ),
                ),
            ],
        );
        self.show(
            DISK,
            &[machine.disk.input + machine.disk.output],
            &format!("{:.0}% busy", machine.disk_busy),
            &format::rate(machine.disk.input + machine.disk.output),
            &disk,
        );
        let flow = machine.network;
        let (down, up) = (format::rate(flow.input), format::rate(flow.output));
        self.show(
            NETWORK,
            &[flow.input, flow.output],
            &format!("\u{2193} {down}"),
            &format!("\u{2193} {down}"),
            &[("Download", down.clone()), ("Upload (dashed)", up)],
        );
        if let Some(gpu) = machine.gpu {
            let programs = format!("{:.0}%", gpu.programs);
            let (values, headline) = match gpu.awake {
                Some(awake) => (vec![awake, gpu.programs], format!("{awake:.0}% awake")),
                None => (vec![gpu.programs], programs.clone()),
            };
            let speed = gpu.speed.map(|speed| match gpu.awake {
                Some(awake) if awake < 1.0 => "Asleep".to_owned(),
                _ => format!("{speed:.0} MHz"),
            });
            let name = match gpu.awake {
                Some(_) => "Your programs (dashed)",
                None => "Your programs",
            };
            self.show(
                GPU,
                &values,
                &headline,
                &headline,
                &[
                    (name, programs),
                    ("Video", format!("{:.0}%", gpu.video)),
                    ("Speed", speed.unwrap_or_else(gone)),
                    ("Memory", size(gpu.memory)),
                ],
            );
        }
        self.cores.show(machine.cores.clone());
    }

    fn show(
        &self,
        part: usize,
        values: &[f64],
        headline: &str,
        summary: &str,
        facts: &[(&str, String)],
    ) {
        let reading = Reading {
            values,
            headline,
            summary,
            facts,
        };
        self.charts.update(part, &reading);
    }
}
