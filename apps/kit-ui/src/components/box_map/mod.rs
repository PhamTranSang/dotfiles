//! Boxes drawn to scale, such as monitors on a desk, to move with the mouse.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::cairo;
use gtk::prelude::{DrawingAreaExtManual, GdkCairoContextExt, GestureDragExt, WidgetExt};

use crate::draw::round;

/// A box in the numbers of the app.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub struct BoxMap {
    pub root: gtk::DrawingArea,
    areas: RefCell<Vec<Area>>,
    /// The one that is moved, and its free place meanwhile.
    held: Cell<Option<(usize, i32, i32)>>,
}

const MARGIN: f64 = 18.0;

impl BoxMap {
    /// `moved` gets the box that the user has let go, and where: which box, x and y.
    pub fn new(moved: impl Fn(usize, i32, i32) + 'static) -> Rc<Self> {
        let area = gtk::DrawingArea::builder()
            .content_height(230)
            .hexpand(true)
            .css_classes(["map"])
            .build();
        let map = Rc::new(BoxMap {
            root: area,
            areas: RefCell::default(),
            held: Cell::default(),
        });
        map.root.set_draw_func({
            let map = Rc::downgrade(&map);
            move |area, cr, _, _| {
                if let Some(map) = map.upgrade()
                    && let Err(error) = map.draw(area, cr)
                {
                    eprintln!("kit-ui: cannot draw a map: {error}");
                }
            }
        });
        let drag = gtk::GestureDrag::new();
        drag.connect_drag_begin({
            let map = Rc::downgrade(&map);
            move |_, x, y| {
                let Some(map) = map.upgrade() else {
                    return;
                };
                let (scale, left, top) = map.view();
                let areas = map.areas.borrow();
                let hit = areas.iter().position(|area| {
                    let (x, y) = ((x - left) / scale, (y - top) / scale);
                    (f64::from(area.x)..f64::from(area.x + area.width)).contains(&x)
                        && (f64::from(area.y)..f64::from(area.y + area.height)).contains(&y)
                });
                // A single one has nowhere to go.
                let hit = hit.filter(|_| areas.len() > 1);
                map.held
                    .set(hit.map(|index| (index, areas[index].x, areas[index].y)));
            }
        });
        drag.connect_drag_update({
            let map = Rc::downgrade(&map);
            move |_, x, y| {
                if let Some(map) = map.upgrade()
                    && let Some((index, ..)) = map.held.get()
                {
                    let (scale, _, _) = map.view();
                    let (x, y) = ((x / scale) as i32, (y / scale) as i32);
                    let (left, top) = {
                        let area = &map.areas.borrow()[index];
                        (area.x, area.y)
                    };
                    map.held.set(Some((index, left + x, top + y)));
                    map.root.queue_draw();
                }
            }
        });
        drag.connect_drag_end({
            let map = Rc::downgrade(&map);
            move |_, x, y| {
                let Some(map) = map.upgrade() else {
                    return;
                };
                let held = map.held.take();
                map.root.queue_draw();
                // Not after a mere click.
                if let Some((index, left, top)) = held.filter(|_| x.abs() + y.abs() > 3.0) {
                    moved(index, left, top);
                }
            }
        });
        map.root.add_controller(drag);
        map
    }

    pub fn show(&self, areas: Vec<Area>) {
        self.areas.replace(areas);
        self.root.queue_draw();
    }

    /// Scale and offset that fit all boxes into the picture.
    fn view(&self) -> (f64, f64, f64) {
        let areas = self.areas.borrow();
        let end = |of: fn(&Area) -> i32| areas.iter().map(of).max();
        let width = f64::from(end(|area| area.x + area.width).unwrap_or(1).max(1));
        let height = f64::from(end(|area| area.y + area.height).unwrap_or(1).max(1));
        let (all_x, all_y) = (f64::from(self.root.width()), f64::from(self.root.height()));
        let scale = ((all_x - 2.0 * MARGIN) / width).min((all_y - 2.0 * MARGIN) / height);
        // Room to move them around.
        let scale = scale.max(0.001) * 0.85;
        (
            scale,
            (all_x - width * scale) / 2.0,
            (all_y - height * scale) / 2.0,
        )
    }

    fn draw(&self, root: &gtk::DrawingArea, cr: &cairo::Context) -> Result<(), cairo::Error> {
        let (scale, left, top) = self.view();
        let color = root.color();
        let (red, green, blue) = (color.red(), color.green(), color.blue());
        // The map has the color of its boxes, and what is around it that of text.
        let text = root.parent().map_or(color, |parent| parent.color());
        let held = self.held.get();
        for (index, area) in self.areas.borrow().iter().enumerate() {
            let moving = held.filter(|(held, ..)| *held == index);
            let (x, y) = moving.map_or((area.x, area.y), |(_, x, y)| (x, y));
            let (x, y) = (left + f64::from(x) * scale, top + f64::from(y) * scale);
            let (width, height) = (
                f64::from(area.width) * scale,
                f64::from(area.height) * scale,
            );
            round(cr, (x + 1.5, y + 1.5), (width - 3.0, height - 3.0), 7.0);
            let strong = if moving.is_some() { 0.3 } else { 0.13 };
            cr.set_source_rgba(red.into(), green.into(), blue.into(), strong);
            cr.fill_preserve()?;
            cr.set_source_rgba(red.into(), green.into(), blue.into(), 0.8);
            cr.set_line_width(1.5);
            cr.stroke()?;
            cr.set_source_color(&text);
            cr.select_font_face(
                "Adwaita Sans",
                cairo::FontSlant::Normal,
                cairo::FontWeight::Normal,
            );
            cr.set_font_size(13.0);
            let size = cr.text_extents(&area.name)?;
            cr.move_to(
                x + (width - size.width()) / 2.0 - size.x_bearing(),
                y + (height - size.height()) / 2.0 - size.y_bearing(),
            );
            cr.show_text(&area.name)?;
        }
        Ok(())
    }
}
