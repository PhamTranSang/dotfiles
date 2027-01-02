//! The icon of a program.

use gtk::gio;

/// Without an icon it shows the one for any program.
pub fn app_icon(icon: Option<&gio::Icon>, size: i32) -> gtk::Image {
    let image = gtk::Image::builder().pixel_size(size).build();
    match icon {
        Some(icon) => image.set_from_gicon(icon),
        None => image.set_icon_name(Some("application-x-executable")),
    }
    image
}
