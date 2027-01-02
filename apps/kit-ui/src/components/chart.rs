//! Lines over the last minute, and bars. The color is that of the widget.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use gtk::cairo::{Context, Error, LinearGradient};
use gtk::gdk::RGBA;
use gtk::prelude::{DrawingAreaExt, DrawingAreaExtManual, WidgetExt};

/// Seconds that a chart shows.
pub const LENGTH: usize = 60;

/// One or two lines, the newest value last.
#[derive(Clone, Default)]
pub struct Series {
    pub lines: Vec<VecDeque<f64>>,
    /// The top of the chart; without it, the largest value sets the top.
    pub top: Option<f64>,
}

impl Series {
    pub fn push(&mut self, values: &[f64]) {
        self.lines.resize(values.len(), VecDeque::new());
        for (line, &value) in self.lines.iter_mut().zip(values) {
            line.push_back(value);
            while line.len() > LENGTH + 1 {
                line.pop_front();
            }
        }
    }

    pub fn height(&self) -> f64 {
        let largest = || self.lines.iter().flatten().copied().fold(0.0, f64::max);
        // Steps of two, from 64 KiB on, keep the scale of a data rate calm.
        self.top.unwrap_or_else(|| {
            let mut top = 65536.0;
            while top < largest() {
                top *= 2.0;
            }
            top
        })
    }
}

/// `large` adds a grid. The color is the CSS color of the widget.
pub fn chart(series: &Rc<RefCell<Series>>, large: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_draw_func({
        let series = series.clone();
        move |area, cr, width, height| {
            let size = (f64::from(width), f64::from(height));
            if let Err(error) = draw(cr, &series.borrow(), area.color(), size, large) {
                eprintln!("kit-ui: cannot draw a chart: {error}");
            }
        }
    });
    area
}

fn color(cr: &Context, color: RGBA, alpha: f64) {
    let part = |value: f32| f64::from(value);
    cr.set_source_rgba(
        part(color.red()),
        part(color.green()),
        part(color.blue()),
        alpha,
    );
}

fn draw(
    cr: &Context,
    series: &Series,
    tint: RGBA,
    (width, height): (f64, f64),
    large: bool,
) -> Result<(), Error> {
    if large {
        color(cr, RGBA::WHITE, 0.055);
        cr.set_line_width(1.0);
        for index in 1..4 {
            let y = (height * f64::from(index) / 4.0).round() + 0.5;
            cr.move_to(0.0, y);
            cr.line_to(width, y);
        }
        for index in 1..6 {
            let x = (width * f64::from(index) / 6.0).round() + 0.5;
            cr.move_to(x, 0.0);
            cr.line_to(x, height);
        }
        cr.stroke()?;
    }
    let stroke = if large { 1.8 } else { 1.3 };
    let top = series.height().max(f64::MIN_POSITIVE);
    for (index, line) in series.lines.iter().enumerate() {
        if line.len() < 2 {
            continue;
        }
        let first = LENGTH + 1 - line.len();
        let x = |index: usize| (first + index) as f64 * width / LENGTH as f64;
        let y = |value: f64| {
            let room = height - stroke;
            stroke / 2.0 + room * (1.0 - (value / top).clamp(0.0, 1.0))
        };
        let trace = || {
            for (index, &value) in line.iter().enumerate() {
                cr.line_to(x(index), y(value));
            }
        };
        // The second line is a quiet one without a ground.
        if index == 0 {
            cr.new_path();
            cr.move_to(x(0), height);
            trace();
            cr.line_to(width, height);
            cr.close_path();
            let ground = LinearGradient::new(0.0, 0.0, 0.0, height);
            for (at, alpha) in [(0.0, 0.34), (1.0, 0.03)] {
                let part = |value: f32| f64::from(value);
                ground.add_color_stop_rgba(
                    at,
                    part(tint.red()),
                    part(tint.green()),
                    part(tint.blue()),
                    alpha,
                );
            }
            cr.set_source(&ground)?;
            cr.fill()?;
        }
        cr.new_path();
        trace();
        if index == 0 {
            color(cr, tint, 1.0);
        } else {
            color(cr, tint, 0.6);
            cr.set_dash(&[4.0, 3.0], 0.0);
        }
        cr.set_line_width(stroke);
        cr.stroke()?;
        cr.set_dash(&[], 0.0);
    }
    Ok(())
}

/// Bars from 0 to 100, such as one for each thread of a processor.
#[derive(Clone)]
pub struct Bars {
    pub root: gtk::DrawingArea,
    values: Rc<RefCell<Vec<f64>>>,
}

impl Bars {
    /// `color` is a name such as "blue".
    pub fn new(color: &str) -> Self {
        let values: Rc<RefCell<Vec<f64>>> = Rc::default();
        let root = bars(&values);
        root.set_content_height(44);
        root.set_css_classes(&["chart", color]);
        Bars { root, values }
    }

    pub fn show(&self, values: Vec<f64>) {
        self.values.replace(values);
        self.root.queue_draw();
    }
}

fn bars(values: &Rc<RefCell<Vec<f64>>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_draw_func({
        let values = values.clone();
        move |area, cr, width, height| {
            let (width, height) = (f64::from(width), f64::from(height));
            let values = values.borrow();
            let gap = 6.0;
            let bar = (width + gap) / values.len().max(1) as f64 - gap;
            for (index, value) in values.iter().enumerate() {
                let x = index as f64 * (bar + gap);
                let high = (height * value / 100.0).max(2.0);
                color(cr, RGBA::WHITE, 0.05);
                cr.rectangle(x, 0.0, bar, height);
                let _ = cr.fill();
                color(cr, area.color(), 0.85);
                cr.rectangle(x, height - high, bar, high);
                let _ = cr.fill();
            }
        }
    });
    area
}
