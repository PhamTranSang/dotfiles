//! The Performance page: a list of the parts of the machine, and one in large.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::pango::EllipsizeMode;
use gtk::prelude::{BoxExt, DrawingAreaExt, GridExt, ListBoxRowExt, WidgetExt};

use crate::chart::{self, Series};
use crate::format;
use crate::gpu;
use crate::sample::{self, Machine, Process};

const PARTS: [&str; 5] = ["CPU", "Memory", "Disk", "Network", "GPU"];

struct Part {
    series: Rc<RefCell<Series>>,
    charts: [gtk::DrawingArea; 2],
    /// In the list.
    summary: gtk::Label,
    /// Above the large chart.
    headline: gtk::Label,
    scale: gtk::Label,
    facts: Facts,
}

/// Names with values, in two columns.
struct Facts {
    grid: gtk::Grid,
    values: RefCell<Vec<(gtk::Label, gtk::Label)>>,
}

pub struct Performance {
    pub page: gtk::Box,
    parts: Vec<Part>,
    cores: Rc<RefCell<Vec<f64>>>,
    core_bars: gtk::DrawingArea,
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = kit::ui::label(text, &[class]);
    label.set_ellipsize(EllipsizeMode::End);
    label
}

impl Facts {
    fn new() -> Self {
        let grid = gtk::Grid::builder()
            .column_homogeneous(true)
            .column_spacing(20)
            .row_spacing(14)
            .build();
        Facts {
            grid,
            values: RefCell::default(),
        }
    }

    fn show(&self, facts: &[(&str, String)]) {
        let mut shown = self.values.borrow_mut();
        for (index, (name, value)) in facts.iter().enumerate() {
            if shown.len() == index {
                let pair = (label("", "fact"), label("", "fact-value"));
                let cell = gtk::Box::new(gtk::Orientation::Vertical, 2);
                cell.append(&pair.0);
                cell.append(&pair.1);
                self.grid
                    .attach(&cell, index as i32 % 4, index as i32 / 4, 1, 1);
                shown.push(pair);
            }
            shown[index].0.set_label(name);
            shown[index].1.set_label(value);
        }
    }
}

impl Performance {
    pub fn new() -> Self {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .css_classes(["parts"])
            .build();
        let stack = gtk::Stack::builder().hexpand(true).build();
        let cores = Rc::default();
        let core_bars = chart::bars(&cores);
        core_bars.set_content_height(44);
        core_bars.add_css_class("cpu");

        let parts = PARTS.map(|name| {
            let class = name.to_lowercase();
            let series = Rc::new(RefCell::new(Series::default()));
            if matches!(name, "CPU" | "Memory" | "GPU") {
                series.borrow_mut().top = Some(100.0);
            }
            let small = chart::chart(&series, false);
            small.set_content_width(58);
            small.set_content_height(34);
            small.set_valign(gtk::Align::Center);
            small.set_css_classes(&["small-chart", &class]);
            let summary = label("", "dim");
            let words = gtk::Box::new(gtk::Orientation::Vertical, 1);
            words.set_valign(gtk::Align::Center);
            words.set_hexpand(true);
            words.append(&label(name, "part"));
            words.append(&summary);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 11);
            line.append(&small);
            line.append(&words);
            list.append(&line);

            let large = chart::chart(&series, true);
            large.set_vexpand(true);
            large.set_content_height(150);
            large.set_css_classes(&["large-chart", &class]);
            let headline = label("", "headline");
            headline.set_valign(gtk::Align::Baseline);
            let device = label(&device(name), "dim");
            device.set_hexpand(true);
            device.set_xalign(1.0);
            device.set_valign(gtk::Align::Baseline);
            let title = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            title.append(&label(name, "title"));
            title.append(&headline);
            title.append(&device);
            let scale = label("", "dim");
            scale.set_hexpand(true);
            scale.set_xalign(1.0);
            let axis = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            axis.append(&label("Last 60 seconds", "dim"));
            axis.append(&scale);
            let facts = Facts::new();
            let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
            page.add_css_class("part-page");
            page.append(&title);
            page.append(&axis);
            page.append(&large);
            if name == "CPU" {
                page.append(&label("Each thread", "dim"));
                page.append(&core_bars);
            }
            page.append(&facts.grid);
            stack.add_named(&page, Some(name));
            Part {
                series,
                charts: [small, large],
                summary,
                headline,
                scale,
                facts,
            }
        });
        if gpu::card().is_none()
            && let Some(row) = list.row_at_index(4)
        {
            row.set_visible(false);
        }
        list.connect_row_selected({
            let stack = stack.clone();
            move |_, row| {
                if let Some(name) = row.and_then(|row| PARTS.get(row.index() as usize)) {
                    stack.set_visible_child_name(name);
                }
            }
        });
        let page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        page.append(&list);
        page.append(&stack);
        Performance {
            page,
            parts: parts.into(),
            cores,
            core_bars,
        }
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

        let [cpu_part, memory_part, disk_part, network_part, gpu_part] = self.parts.as_slice()
        else {
            return;
        };
        let speed = machine.frequency.map(|value| format!("{value:.2} GHz"));
        let summary = match &warmth {
            Some(warmth) => format!("{:.0}%  {warmth}", machine.cpu),
            None => format!("{:.0}%", machine.cpu),
        };
        cpu_part.update(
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
        memory_part.update(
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
        disk_part.update(
            &[machine.disk.input + machine.disk.output],
            &format!("{:.0}% busy", machine.disk_busy),
            &format::rate(machine.disk.input + machine.disk.output),
            &disk,
        );
        let flow = machine.network;
        let (down, up) = (format::rate(flow.input), format::rate(flow.output));
        network_part.update(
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
            gpu_part.update(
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
        self.cores.replace(machine.cores.clone());
        self.core_bars.queue_draw();
    }
}

impl Part {
    fn update(&self, values: &[f64], headline: &str, summary: &str, facts: &[(&str, String)]) {
        self.series.borrow_mut().push(values);
        self.headline.set_label(headline);
        self.summary.set_label(summary);
        let series = self.series.borrow();
        let top = series.height();
        self.scale.set_label(&match series.top {
            Some(top) => format!("{top:.0}%"),
            None => format::rate(top),
        });
        self.facts.show(facts);
        for chart in &self.charts {
            chart.queue_draw();
        }
    }
}

fn device(part: &str) -> String {
    match part {
        "CPU" => sample::cpu_model(),
        "Disk" => sample::disk_model(),
        "Network" => sample::network_devices().join(", "),
        "GPU" => gpu::model(),
        _ => String::new(),
    }
}
