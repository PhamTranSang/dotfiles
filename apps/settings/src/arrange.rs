//! Where the monitors stand: numbers, and a picture to move them with.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::{DrawingAreaExtManual, GdkCairoContextExt, GestureDragExt, WidgetExt};
use gtk::{cairo, gdk};
use kit::theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Place {
    fn right(self) -> i32 {
        self.x + self.width
    }

    fn bottom(self) -> i32 {
        self.y + self.height
    }

    fn overlaps(self, other: Place) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// Starts all places at 0,0, as sway advises.
pub fn normalize(places: &mut [Place]) {
    let left = places.iter().map(|place| place.x).min().unwrap_or(0);
    let top = places.iter().map(|place| place.y).min().unwrap_or(0);
    for place in places {
        place.x -= left;
        place.y -= top;
    }
}

/// Gives one a new size. Those to its right and below it move along.
pub fn resize(places: &mut [Place], index: usize, width: i32, height: i32) {
    let old = places[index];
    places[index].width = width;
    places[index].height = height;
    for (other, place) in places.iter_mut().enumerate() {
        if other == index {
            continue;
        }
        if place.x >= old.right() {
            place.x += width - old.width;
        } else if place.y >= old.bottom() {
            place.y += height - old.height;
        }
    }
    // Another one may have grown into the way.
    let wanted = places[index];
    if places.len() > 1 {
        places[index] = snap(places, index, wanted);
    }
}

/// The nearest place that touches another monitor and covers none. Close to
/// it, edges and middles line up.
pub fn snap(places: &[Place], index: usize, wanted: Place) -> Place {
    let others = || {
        let all = places.iter().enumerate();
        all.filter(|(other, _)| *other != index)
            .map(|(_, place)| *place)
    };
    // Along the shared edge, which stays at least a quarter long.
    let slide = |at: i32, length: i32, start: i32, other: i32| {
        let least = length.min(other) / 4;
        let at = at.clamp(start - length + least, start + other - least);
        let lines = [start, start + (other - length) / 2, start + other - length];
        let near = lines.into_iter().min_by_key(|line| (line - at).abs());
        near.filter(|line| (line - at).abs() < 120).unwrap_or(at)
    };
    let mut found: Vec<Place> = Vec::new();
    for other in others() {
        let y = slide(wanted.y, wanted.height, other.y, other.height);
        let x = slide(wanted.x, wanted.width, other.x, other.width);
        for (x, y) in [
            (other.x - wanted.width, y),
            (other.right(), y),
            (x, other.y - wanted.height),
            (x, other.bottom()),
        ] {
            found.push(Place { x, y, ..wanted });
        }
    }
    found
        .into_iter()
        .filter(|place| !others().any(|other| place.overlaps(other)))
        .min_by_key(|place| {
            let (x, y) = (i64::from(place.x - wanted.x), i64::from(place.y - wanted.y));
            x * x + y * y
        })
        .unwrap_or(wanted)
}

/// The picture. `moved` runs after the user has put one elsewhere.
pub struct Map {
    pub area: gtk::DrawingArea,
    places: RefCell<Vec<(String, Place)>>,
    /// The one that is moved, and its free place meanwhile.
    held: Cell<Option<(usize, Place)>>,
}

const MARGIN: f64 = 18.0;

impl Map {
    pub fn new(moved: impl Fn(Vec<Place>) + 'static) -> Rc<Self> {
        let area = gtk::DrawingArea::builder()
            .content_height(230)
            .hexpand(true)
            .css_classes(["map"])
            .build();
        let map = Rc::new(Map {
            area,
            places: RefCell::default(),
            held: Cell::default(),
        });
        map.area.set_draw_func({
            let map = Rc::downgrade(&map);
            move |area, cr, _, _| {
                if let Some(map) = map.upgrade()
                    && let Err(error) = map.draw(area, cr)
                {
                    eprintln!("settings: cannot draw the monitors: {error}");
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
                let places = map.places.borrow();
                let hit = places.iter().position(|(_, place)| {
                    let (x, y) = ((x - left) / scale, (y - top) / scale);
                    (f64::from(place.x)..f64::from(place.right())).contains(&x)
                        && (f64::from(place.y)..f64::from(place.bottom())).contains(&y)
                });
                // A single one has nowhere to go.
                let hit = hit.filter(|_| places.len() > 1);
                map.held.set(hit.map(|index| (index, places[index].1)));
            }
        });
        drag.connect_drag_update({
            let map = Rc::downgrade(&map);
            move |_, x, y| {
                if let Some(map) = map.upgrade()
                    && let Some((index, _)) = map.held.get()
                {
                    let (scale, _, _) = map.view();
                    let mut place = map.places.borrow()[index].1;
                    place.x += (x / scale) as i32;
                    place.y += (y / scale) as i32;
                    map.held.set(Some((index, place)));
                    map.area.queue_draw();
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
                map.area.queue_draw();
                // Not after a mere click.
                if let Some((index, wanted)) = held.filter(|_| x.abs() + y.abs() > 3.0) {
                    let mut places: Vec<Place> = map
                        .places
                        .borrow()
                        .iter()
                        .map(|(_, place)| *place)
                        .collect();
                    places[index] = snap(&places, index, wanted);
                    normalize(&mut places);
                    moved(places);
                }
            }
        });
        map.area.add_controller(drag);
        map
    }

    pub fn show(&self, places: Vec<(String, Place)>) {
        self.places.replace(places);
        self.area.queue_draw();
    }

    /// Scale and offset that fit all monitors into the picture.
    fn view(&self) -> (f64, f64, f64) {
        let places = self.places.borrow();
        let end = |of: fn(Place) -> i32| places.iter().map(|(_, place)| of(*place)).max();
        let width = f64::from(end(Place::right).unwrap_or(1).max(1));
        let height = f64::from(end(Place::bottom).unwrap_or(1).max(1));
        let (all_x, all_y) = (f64::from(self.area.width()), f64::from(self.area.height()));
        let scale = ((all_x - 2.0 * MARGIN) / width).min((all_y - 2.0 * MARGIN) / height);
        // Room to move them around.
        let scale = scale.max(0.001) * 0.85;
        (
            scale,
            (all_x - width * scale) / 2.0,
            (all_y - height * scale) / 2.0,
        )
    }

    fn draw(&self, area: &gtk::DrawingArea, cr: &cairo::Context) -> Result<(), cairo::Error> {
        let (scale, left, top) = self.view();
        let color = area.color();
        let (red, green, blue) = (color.red(), color.green(), color.blue());
        let colors = theme::colors();
        let text = theme::value(&colors, "text").and_then(|text| gdk::RGBA::parse(text).ok());
        let text = text.unwrap_or(color);
        let held = self.held.get();
        for (index, (name, place)) in self.places.borrow().iter().enumerate() {
            let moving = held.filter(|(held, _)| *held == index);
            let place = moving.map_or(*place, |(_, place)| place);
            let (x, y) = (
                left + f64::from(place.x) * scale,
                top + f64::from(place.y) * scale,
            );
            let (width, height) = (
                f64::from(place.width) * scale,
                f64::from(place.height) * scale,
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
            let size = cr.text_extents(name)?;
            cr.move_to(
                x + (width - size.width()) / 2.0 - size.x_bearing(),
                y + (height - size.height()) / 2.0 - size.y_bearing(),
            );
            cr.show_text(name)?;
        }
        Ok(())
    }
}

pub fn round(cr: &cairo::Context, at: (f64, f64), size: (f64, f64), radius: f64) {
    use std::f64::consts::FRAC_PI_2;
    let (left, top) = (at.0 + radius, at.1 + radius);
    let (right, bottom) = (at.0 + size.0 - radius, at.1 + size.1 - radius);
    cr.new_sub_path();
    cr.arc(right, top, radius, -FRAC_PI_2, 0.0);
    cr.arc(right, bottom, radius, 0.0, FRAC_PI_2);
    cr.arc(left, bottom, radius, FRAC_PI_2, 2.0 * FRAC_PI_2);
    cr.arc(left, top, radius, 2.0 * FRAC_PI_2, 3.0 * FRAC_PI_2);
    cr.close_path();
}

#[cfg(test)]
mod tests {
    use super::{Place, normalize, resize, snap};

    fn place(x: i32, y: i32, width: i32, height: i32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn puts_a_monitor_beside_another() {
        let wide = place(0, 0, 2560, 1080);
        let small = place(320, 1080, 1920, 1080);
        let places = [wide, small];
        let at = |x, y| {
            let found = snap(&places, 1, place(x, y, 1920, 1080));
            (found.x, found.y)
        };
        // In the middle below, where it nearly is.
        assert_eq!(at(300, 1100), (320, 1080));
        // To the right, with the tops in line.
        assert_eq!(at(2700, 40), (2560, 0));
        // Dropped on top of it.
        assert_eq!(at(320, 700), (320, 1080));
        // Far away to the left: still touches.
        let (x, y) = at(-9000, 400);
        assert_eq!(x, -1920);
        assert!((-1079..1080).contains(&y));
    }

    #[test]
    fn moves_neighbours_along() {
        let mut places = [place(0, 0, 2560, 1080), place(2560, 0, 1920, 1080)];
        resize(&mut places, 0, 1280, 540);
        assert_eq!(places[0], place(0, 0, 1280, 540));
        assert_eq!(places[1].x, 1280);
        let mut places = [place(-100, 50, 10, 10), place(0, 90, 10, 10)];
        normalize(&mut places);
        assert_eq!((places[0].x, places[0].y, places[1].x), (0, 0, 100));
    }
}
