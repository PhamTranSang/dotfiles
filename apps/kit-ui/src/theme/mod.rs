//! Colors, sizes and the style of the components.
//!
//! The colors come from a file with a line such as `@define-color accent #f0a040;`
//! for each. An app that is open follows a change of the file at once.

use std::path::Path;

use gtk::prelude::{FileExt, FileMonitorExt};
use gtk::{gdk, gio};

/// The colors without a file.
pub const COLORS: &str = include_str!("colors.css");
/// Of everything in this library. Later rules win over earlier ones.
const STYLES: [&str; 25] = [
    include_str!("tokens.css"),
    include_str!("base.css"),
    include_str!("../components/text/style.css"),
    include_str!("../layout/shell/style.css"),
    include_str!("../components/card/style.css"),
    include_str!("../components/form/style.css"),
    include_str!("../components/button/style.css"),
    include_str!("../components/entry/style.css"),
    include_str!("../components/slider/style.css"),
    include_str!("../components/switch/style.css"),
    include_str!("../components/dropdown/style.css"),
    include_str!("../layout/popup/style.css"),
    include_str!("../components/box_map/style.css"),
    include_str!("../components/calendar/style.css"),
    include_str!("../components/chart_list/style.css"),
    include_str!("../components/color_picker/style.css"),
    include_str!("../components/facts/style.css"),
    include_str!("../components/gallery/style.css"),
    include_str!("../components/item_row/style.css"),
    include_str!("../components/menu_picker/style.css"),
    include_str!("../components/meter/style.css"),
    include_str!("../components/swatches/style.css"),
    include_str!("../components/table/style.css"),
    include_str!("../components/tile/style.css"),
    include_str!("../components/prompt/style.css"),
];

/// Loads the style of all components, in the colors of the file. Call it once,
/// when the app starts.
pub fn load(file: &Path) {
    let colors = gtk::CssProvider::new();
    show(&colors, file);
    add(&colors);
    let css = gtk::CssProvider::new();
    css.load_from_string(&STYLES.concat());
    add(&css);

    let watched = gio::File::for_path(file);
    let monitor = watched.monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE);
    if let Ok(monitor) = monitor {
        let file = file.to_owned();
        monitor.connect_changed(move |_, _, _, _| show(&colors, &file));
        // As long as the app runs.
        std::mem::forget(monitor);
    }
}

/// For a screen with a style of its own.
pub fn load_only(style: &str) {
    settings().set_gtk_application_prefer_dark_theme(true);
    let css = gtk::CssProvider::new();
    css.load_from_string(style);
    add(&css);
}

/// What is in the file now, or else the colors that are built in.
pub fn colors(file: &Path) -> String {
    let text = std::fs::read_to_string(file).ok();
    text.filter(|text| value(text, "ground").is_some())
        .unwrap_or_else(|| COLORS.to_owned())
}

/// The color `name` in a style, such as `#191919`.
pub fn value<'a>(style: &'a str, name: &str) -> Option<&'a str> {
    style.lines().find_map(|line| {
        let mut words = line.strip_prefix("@define-color ")?.split_whitespace();
        (words.next()? == name).then(|| words.next().map(|word| word.trim_end_matches(';')))?
    })
}

/// From 0 for black to 1 for white, as the eye sees it.
pub fn brightness(color: &gdk::RGBA) -> f32 {
    0.299 * color.red() + 0.587 * color.green() + 0.114 * color.blue()
}

/// Such as `#1793d1`.
pub fn hex(color: &gdk::RGBA) -> String {
    let byte = |part: f32| (part * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.red()),
        byte(color.green()),
        byte(color.blue())
    )
}

fn show(provider: &gtk::CssProvider, file: &Path) {
    let colors = colors(file);
    let ground = value(&colors, "ground").and_then(|ground| gdk::RGBA::parse(ground).ok());
    let dark = ground.is_none_or(|ground| brightness(&ground) < 0.5);
    // For the parts that the styles leave to GTK.
    settings().set_gtk_application_prefer_dark_theme(dark);
    provider.load_from_string(&colors);
}

fn display() -> gdk::Display {
    gdk::Display::default().expect("GTK has a display after startup")
}

fn settings() -> gtk::Settings {
    gtk::Settings::for_display(&display())
}

fn add(css: &gtk::CssProvider) {
    gtk::style_context_add_provider_for_display(&display(), css, gtk::STYLE_PROVIDER_PRIORITY_USER);
}

#[cfg(test)]
mod tests;
