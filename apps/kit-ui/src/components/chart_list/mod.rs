//! A list of things that are measured, each with a small chart, and one of them
//! in large with its numbers.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::pango::EllipsizeMode;
use gtk::prelude::{BoxExt, DrawingAreaExt, GridExt, ListBoxRowExt, WidgetExt};

use super::chart::{LENGTH, Series, chart};
use super::text;
use crate::layout::{hbox, vbox};

/// The numbers below a chart stand in this many columns.
const COLUMNS: i32 = 4;

/// What is measured.
pub struct ChartInfo {
    pub name: &'static str,
    /// Such as "blue", see chart_list.css.
    pub color: &'static str,
    /// Such as the name of the device.
    pub about: String,
    /// The top of the chart; without it, the largest value sets the top.
    pub top: Option<f64>,
    /// Writes a value for the top of the scale.
    pub unit: fn(f64) -> String,
    /// A title and a widget between the chart and the numbers.
    pub extra: Option<(&'static str, gtk::Widget)>,
}

/// New numbers for one of them.
pub struct Reading<'a> {
    /// One for each line of the chart; the second line is a quiet one.
    pub values: &'a [f64],
    /// Above the large chart.
    pub headline: &'a str,
    /// In the list.
    pub summary: &'a str,
    pub facts: &'a [(&'a str, String)],
}

pub struct ChartList {
    pub root: gtk::Box,
    list: gtk::ListBox,
    entries: Vec<Entry>,
}

struct Entry {
    series: Rc<RefCell<Series>>,
    charts: [gtk::DrawingArea; 2],
    summary: gtk::Label,
    headline: gtk::Label,
    scale: gtk::Label,
    unit: fn(f64) -> String,
    facts: Facts,
}

/// Names with values.
struct Facts {
    grid: gtk::Grid,
    values: RefCell<Vec<(gtk::Label, gtk::Label)>>,
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = text::label(text, &[class]);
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
                let cell = vbox(2);
                cell.append(&pair.0);
                cell.append(&pair.1);
                let (column, row) = (index as i32 % COLUMNS, index as i32 / COLUMNS);
                self.grid.attach(&cell, column, row, 1, 1);
                shown.push(pair);
            }
            shown[index].0.set_label(name);
            shown[index].1.set_label(value);
        }
    }
}

impl ChartList {
    pub fn new(infos: &[ChartInfo]) -> Self {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .css_classes(["chart-list"])
            .build();
        let stack = gtk::Stack::builder().hexpand(true).build();
        let names: Vec<&'static str> = infos.iter().map(|info| info.name).collect();
        let entries = infos.iter().map(|info| {
            let (entry, line, page) = Entry::new(info);
            list.append(&line);
            stack.add_named(&page, Some(info.name));
            entry
        });
        let entries = entries.collect();
        list.connect_row_selected({
            let stack = stack.clone();
            move |_, row| {
                if let Some(name) = row.and_then(|row| names.get(row.index() as usize)) {
                    stack.set_visible_child_name(name);
                }
            }
        });
        let root = hbox(0, &[]);
        root.append(&list);
        root.append(&stack);
        ChartList {
            root,
            list,
            entries,
        }
    }

    /// For what this machine does not have.
    pub fn hide(&self, index: usize) {
        if let Some(row) = self.list.row_at_index(index as i32) {
            row.set_visible(false);
        }
    }

    pub fn update(&self, index: usize, reading: &Reading) {
        let Some(entry) = self.entries.get(index) else {
            return;
        };
        entry.series.borrow_mut().push(reading.values);
        entry.headline.set_label(reading.headline);
        entry.summary.set_label(reading.summary);
        let top = entry.series.borrow().height();
        entry.scale.set_label(&(entry.unit)(top));
        entry.facts.show(reading.facts);
        for chart in &entry.charts {
            chart.queue_draw();
        }
    }
}

impl Entry {
    /// Also returns its line in the list and its page.
    fn new(info: &ChartInfo) -> (Self, gtk::Box, gtk::Box) {
        let series = Rc::new(RefCell::new(Series {
            top: info.top,
            ..Series::default()
        }));
        let small = chart(&series, false);
        small.set_content_width(58);
        small.set_content_height(34);
        small.set_valign(gtk::Align::Center);
        small.set_css_classes(&["chart", "small", info.color]);
        let summary = label("", "dim");
        let words = vbox(1);
        words.set_valign(gtk::Align::Center);
        words.set_hexpand(true);
        words.append(&label(info.name, "name"));
        words.append(&summary);
        let line = hbox(11, &[]);
        line.append(&small);
        line.append(&words);

        let large = chart(&series, true);
        large.set_vexpand(true);
        large.set_content_height(150);
        large.set_css_classes(&["chart", "large", info.color]);
        let headline = label("", "reading");
        headline.set_valign(gtk::Align::Baseline);
        let about = label(&info.about, "dim");
        about.set_hexpand(true);
        about.set_xalign(1.0);
        about.set_valign(gtk::Align::Baseline);
        let title = hbox(12, &[]);
        title.append(&label(info.name, "title"));
        title.append(&headline);
        title.append(&about);
        let scale = label("", "dim");
        scale.set_hexpand(true);
        scale.set_xalign(1.0);
        let axis = hbox(0, &[]);
        axis.append(&label(&format!("Last {LENGTH} seconds"), "dim"));
        axis.append(&scale);
        let facts = Facts::new();
        let page = vbox(10);
        page.add_css_class("chart-page");
        page.append(&title);
        page.append(&axis);
        page.append(&large);
        if let Some((title, widget)) = &info.extra {
            page.append(&label(title, "dim"));
            page.append(widget);
        }
        page.append(&facts.grid);
        let entry = Entry {
            series,
            charts: [small, large],
            summary,
            headline,
            scale,
            unit: info.unit,
            facts,
        };
        (entry, line, page)
    }
}
