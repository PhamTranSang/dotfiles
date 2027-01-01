//! Colors, fonts and the style of common widgets.
//!
//! The colors come from `sway/colors.css`, which the app Settings writes. An app
//! that is open follows a change at once.

use std::path::PathBuf;

use gtk::prelude::{FileExt, FileMonitorExt};
use gtk::{gdk, gio, glib};

/// The colors without a file, and those of the lock screen.
pub const COLORS: &str = include_str!("colors.css");
const WIDGETS: &str = include_str!("widgets.css");

/// Loads the colors, the common style and then that of the app.
pub fn load(app: &str) {
    let colors = gtk::CssProvider::new();
    show(&colors);
    add(&colors);
    let css = gtk::CssProvider::new();
    css.load_from_string(&[WIDGETS, app].concat());
    add(&css);

    let file = gio::File::for_path(file());
    let monitor = file.monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE);
    if let Ok(monitor) = monitor {
        monitor.connect_changed(move |_, _, _, _| show(&colors));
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

pub fn file() -> PathBuf {
    glib::user_config_dir().join("sway/colors.css")
}

/// What is in the file now, or else the colors that are built in.
pub fn colors() -> String {
    let text = std::fs::read_to_string(file()).ok();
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

fn show(provider: &gtk::CssProvider) {
    let colors = colors();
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
mod tests {
    use super::{COLORS, value};

    #[test]
    fn finds_a_color() {
        assert_eq!(value(COLORS, "accent"), Some("#f0a040"));
        assert_eq!(value(COLORS, "on_accent"), Some("#1b1206"));
        assert_eq!(value(COLORS, "acc"), None);
    }
}
