//! The wallpaper of the desktop, darkened, behind everything else.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gtk::cairo::{Context, Error, Filter, Format, ImageSurface};
use gtk::prelude::{
    DrawingAreaExtManual, MonitorExt, ObjectExt, TextureExt, TextureExtManual, WidgetExt,
};
use gtk::{gdk, gio, glib};

/// The picture that `sway-auto-wallpaper` shows on such a monitor.
fn picture(monitor: &gdk::Monitor) -> &'static str {
    let size = monitor.geometry();
    let ultrawide = f64::from(size.width()) >= 2.1 * f64::from(size.height());
    if ultrawide {
        "sway-arch-night-21x9.png"
    } else {
        "sway-arch-night.png"
    }
}

/// Shows the plain window color until the picture is loaded, or without one:
/// the lock must not wait for it.
pub fn new(monitor: &gdk::Monitor, pictures: &Path) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    let image: Rc<RefCell<Option<ImageSurface>>> = Rc::default();
    let scaled: RefCell<Option<(i32, i32, i32, ImageSurface)>> = RefCell::default();
    area.set_draw_func({
        let image = image.clone();
        move |area, cr, width, height| {
            let Some(image) = &*image.borrow() else {
                return;
            };
            let (scale, mut scaled) = (area.scale_factor(), scaled.borrow_mut());
            if !matches!(&*scaled, Some((w, h, s, _)) if (*w, *h, *s) == (width, height, scale)) {
                *scaled = fill(image, width, height, scale)
                    .map_err(|error| eprintln!("lock-screen: cannot scale the wallpaper: {error}"))
                    .ok()
                    .map(|surface| (width, height, scale, surface));
            }
            if let Some((.., surface)) = &*scaled {
                crate::paint::report(
                    cr.set_source_surface(surface, 0.0, 0.0)
                        .and_then(|()| cr.paint()),
                );
            }
        }
    });
    let path = pictures.join(picture(monitor));
    let weak = area.downgrade();
    glib::spawn_future_local(async move {
        let load = gio::spawn_blocking(move || {
            gdk::Texture::from_filename(&path)
                .map_err(|error| eprintln!("lock-screen: {}: {error}", path.display()))
                .ok()
        });
        if let (Ok(Some(texture)), Some(area)) = (load.await, weak.upgrade()) {
            *image.borrow_mut() = surface(&texture);
            area.queue_draw();
        }
    });
    area
}

fn surface(texture: &gdk::Texture) -> Option<ImageSurface> {
    let (width, height) = (texture.width(), texture.height());
    let stride = Format::ARgb32.stride_for_width(width as u32).ok()?;
    let mut pixels = vec![0; stride as usize * height as usize];
    texture.download(&mut pixels, stride as usize);
    ImageSurface::create_for_data(pixels, Format::ARgb32, width, height, stride).ok()
}

/// Covers the monitor like `fill` in the sway config.
fn fill(image: &ImageSurface, width: i32, height: i32, scale: i32) -> Result<ImageSurface, Error> {
    let surface = ImageSurface::create(Format::Rgb24, width * scale, height * scale)?;
    surface.set_device_scale(f64::from(scale), f64::from(scale));
    let cr = Context::new(&surface)?;
    let (width, height) = (f64::from(width), f64::from(height));
    let (from_width, from_height) = (f64::from(image.width()), f64::from(image.height()));
    let zoom = (width / from_width).max(height / from_height);
    cr.save()?;
    cr.translate(
        (width - from_width * zoom) / 2.0,
        (height - from_height * zoom) / 2.0,
    );
    cr.scale(zoom, zoom);
    cr.set_source_surface(image, 0.0, 0.0)?;
    cr.source().set_filter(Filter::Good);
    cr.paint()?;
    cr.restore()?;
    cr.set_source_rgba(3.0 / 255.0, 6.0 / 255.0, 16.0 / 255.0, 0.45);
    cr.paint()?;
    drop(cr);
    Ok(surface)
}
