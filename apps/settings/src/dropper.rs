//! Takes a color from the screen, with a magnifier in place of the pointer.

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::rc::Rc;

use gtk::prelude::{
    DisplayExt, DrawingAreaExtManual, FixedExt, GestureSingleExt, GtkWindowExt, ListModelExtManual,
    MonitorExt, ObjectExt, WidgetExt,
};
use gtk::{cairo, gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

/// How many pixels the magnifier shows in a line, and how large each is.
const SEEN: i32 = 15;
const ZOOM: i32 = 10;
const SIZE: i32 = SEEN * ZOOM;

/// A picture of one monitor.
struct Shot {
    width: i32,
    height: i32,
    /// Red, green and blue, line by line.
    pixels: glib::Bytes,
}

impl Shot {
    /// From a binary PPM file, as grim writes it.
    fn parse(file: &[u8]) -> Option<Self> {
        let mut rest = file;
        let mut word = || {
            let end = rest.iter().position(u8::is_ascii_whitespace)?;
            let word = str::from_utf8(&rest[..end]).ok()?;
            rest = &rest[end + 1..];
            Some(word)
        };
        if word()? != "P6" {
            return None;
        }
        let (width, height) = (word()?.parse().ok()?, word()?.parse().ok()?);
        if word()? != "255" || width < 1 || height < 1 {
            return None;
        }
        let complete = rest.len() == width as usize * height as usize * 3;
        complete.then(|| Shot {
            width,
            height,
            pixels: glib::Bytes::from(rest),
        })
    }

    async fn take(monitor: &gdk::Monitor) -> Result<Self, String> {
        let name = monitor.connector().ok_or("A monitor has no name")?;
        let command = ["grim", "-t", "ppm", "-o", &name, "-"].map(std::ffi::OsStr::new);
        let grim = gio::Subprocess::newv(&command, gio::SubprocessFlags::STDOUT_PIPE)
            .map_err(|error| error.to_string())?;
        let output = grim.communicate_future(None).await;
        let (file, _) = output.map_err(|error| error.to_string())?;
        file.and_then(|file| Shot::parse(&file))
            .ok_or_else(|| format!("grim has no picture of {name}"))
    }

    fn color(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * 3;
        self.pixels.get(at..at + 3)?.try_into().ok()
    }
}

type Done = Box<dyn FnOnce(Option<[u8; 3]>)>;

/// Windows over all monitors, until a click or Esc.
struct Dropper {
    windows: RefCell<Vec<gtk::Window>>,
    done: RefCell<Option<Done>>,
}

pub fn is_there() -> bool {
    glib::find_program_in_path("grim").is_some() && gtk4_layer_shell::is_supported()
}

/// Calls `done` with the color under the click, or nothing after Esc.
pub async fn pick(done: impl FnOnce(Option<[u8; 3]>) + 'static) {
    let monitors = gdk::Display::default().map(|display| display.monitors());
    let monitors = monitors.iter().flat_map(|list| list.iter::<gdk::Monitor>());
    let mut shots = Vec::new();
    for monitor in monitors.flatten() {
        match Shot::take(&monitor).await {
            Ok(shot) => shots.push((monitor, shot)),
            Err(error) => eprintln!("settings: cannot take a color: {error}"),
        }
    }
    if shots.is_empty() {
        return done(None);
    }
    let dropper = Rc::new(Dropper {
        windows: RefCell::default(),
        done: RefCell::new(Some(Box::new(done))),
    });
    for (monitor, shot) in shots {
        let window = dropper.window(&monitor, Rc::new(shot));
        dropper.windows.borrow_mut().push(window);
    }
    for window in dropper.windows.borrow().iter() {
        window.present();
    }
}

impl Dropper {
    fn finish(&self, color: Option<[u8; 3]>) {
        for window in self.windows.take() {
            window.destroy();
        }
        if let Some(done) = self.done.take() {
            done(color);
        }
    }

    fn window(self: &Rc<Self>, monitor: &gdk::Monitor, shot: Rc<Shot>) -> gtk::Window {
        let stride = shot.width as usize * 3;
        let format = gdk::MemoryFormat::R8g8b8;
        let texture =
            gdk::MemoryTexture::new(shot.width, shot.height, format, &shot.pixels, stride);
        let picture = gtk::Picture::builder()
            .paintable(&texture)
            .content_fit(gtk::ContentFit::Fill)
            .build();

        // In pixels of the picture.
        let place = Rc::new(Cell::new((0, 0)));
        let glass = gtk::DrawingArea::builder()
            .content_width(SIZE)
            .content_height(SIZE)
            .visible(false)
            .build();
        glass.set_draw_func({
            let (shot, place) = (shot.clone(), place.clone());
            move |_, cr, _, _| {
                if let Err(error) = draw(cr, &shot, place.get()) {
                    eprintln!("settings: cannot draw the magnifier: {error}");
                }
            }
        });
        let layer = gtk::Fixed::builder().can_target(false).build();
        layer.put(&glass, 0.0, 0.0);
        let all = gtk::Overlay::builder().child(&picture).build();
        all.add_overlay(&layer);

        let window = gtk::Window::builder()
            .child(&all)
            .css_classes(["dropper"])
            .build();
        window.init_layer_shell();
        window.set_namespace(Some("color-picker"));
        window.set_monitor(Some(monitor));
        window.set_layer(Layer::Overlay);
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            window.set_anchor(edge, true);
        }
        // The magnifier shows the place.
        window.set_cursor_from_name(Some("none"));

        let pointer = gtk::EventControllerMotion::new();
        let follow = {
            let (glass, shot) = (glass.clone(), shot.clone());
            let (all, place) = (all.downgrade(), place.clone());
            move |x: f64, y: f64| {
                let Some(all) = all.upgrade() else {
                    return;
                };
                let pixel = |at: f64, pixels: i32, size: i32| {
                    let pixel = (at * f64::from(pixels) / f64::from(size.max(1))).floor();
                    (pixel as i32).clamp(0, pixels - 1)
                };
                place.set((
                    pixel(x, shot.width, all.width()),
                    pixel(y, shot.height, all.height()),
                ));
                let half = f64::from(SIZE) / 2.0;
                layer.move_(&glass, x - half, y - half);
                glass.set_visible(true);
                glass.queue_draw();
            }
        };
        pointer.connect_enter({
            let follow = follow.clone();
            move |_, x, y| follow(x, y)
        });
        pointer.connect_motion(move |_, x, y| follow(x, y));
        pointer.connect_leave(move |_| glass.set_visible(false));
        all.add_controller(pointer);

        let click = gtk::GestureClick::builder().button(0).build();
        click.connect_pressed({
            let this = self.clone();
            move |click, _, _, _| {
                let (x, y) = place.get();
                let chosen = click.current_button() == gdk::BUTTON_PRIMARY;
                this.finish(shot.color(x, y).filter(|_| chosen));
            }
        });
        all.add_controller(click);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed({
            let this = self.clone();
            move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    this.finish(None);
                }
                glib::Propagation::Stop
            }
        });
        window.add_controller(keys);
        window
    }
}

/// The pixels around `place`, with a frame on the one in the middle.
fn draw(cr: &cairo::Context, shot: &Shot, place: (i32, i32)) -> Result<(), cairo::Error> {
    let (size, zoom) = (f64::from(SIZE), f64::from(ZOOM));
    let center = size / 2.0;
    cr.save()?;
    cr.arc(center, center, center - 2.0, 0.0, TAU);
    cr.clip();
    cr.set_source_rgb(0.1, 0.1, 0.1);
    cr.paint()?;
    cr.set_antialias(cairo::Antialias::None);
    for row in 0..SEEN {
        for column in 0..SEEN {
            let (x, y) = (place.0 + column - SEEN / 2, place.1 + row - SEEN / 2);
            if let Some(color) = shot.color(x, y) {
                let [red, green, blue] = color.map(|part| f64::from(part) / 255.0);
                cr.set_source_rgb(red, green, blue);
                cr.rectangle(f64::from(column) * zoom, f64::from(row) * zoom, zoom, zoom);
                cr.fill()?;
            }
        }
    }
    cr.restore()?;

    // Dark and light, to show on any color.
    let corner = f64::from(SEEN / 2) * zoom;
    for (grow, light) in [(1.5, 0.0), (0.5, 1.0)] {
        cr.rectangle(
            corner - grow,
            corner - grow,
            zoom + 2.0 * grow,
            zoom + 2.0 * grow,
        );
        cr.set_source_rgb(light, light, light);
        cr.set_line_width(1.0);
        cr.stroke()?;
    }
    for (radius, width, light) in [(center - 2.0, 4.0, 0.0), (center - 2.0, 2.0, 1.0)] {
        cr.arc(center, center, radius, 0.0, TAU);
        cr.set_source_rgb(light, light, light);
        cr.set_line_width(width);
        cr.stroke()?;
    }

    if let Some([red, green, blue]) = shot.color(place.0, place.1) {
        let text = format!("#{red:02x}{green:02x}{blue:02x}");
        cr.select_font_face(
            "JetBrainsMono Nerd Font",
            cairo::FontSlant::Normal,
            cairo::FontWeight::Normal,
        );
        cr.set_font_size(12.0);
        let wide = cr.text_extents(&text)?.x_advance();
        // At the bottom of the screen only the upper half shows.
        let below = place.1 < shot.height - SIZE / 2;
        let y = if below { size - 42.0 } else { 22.0 };
        let (width, height) = (wide + 14.0, 20.0);
        crate::arrange::round(cr, (center - width / 2.0, y), (width, height), 6.0);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.8);
        cr.fill()?;
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.move_to(center - wide / 2.0, y + 14.5);
        cr.show_text(&text)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Shot;

    #[test]
    fn reads_a_picture() {
        // The first color is also a line break, which belongs to the pixels.
        let file = b"P6\n2 1\n255\n\n\x02\x03\xff\x00\x10";
        let shot = Shot::parse(file).unwrap();
        assert_eq!(shot.color(0, 0), Some([10, 2, 3]));
        assert_eq!(shot.color(1, 0), Some([255, 0, 16]));
        for (x, y) in [(2, 0), (0, 1), (-1, 0)] {
            assert_eq!(shot.color(x, y), None);
        }
        assert!(Shot::parse(&file[..file.len() - 1]).is_none());
        assert!(Shot::parse(b"").is_none());
    }
}
