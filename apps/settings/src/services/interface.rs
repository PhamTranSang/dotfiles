//! What GTK and the apps that ask it go by. It is not part of the settings of sway.

use gtk::gio;
use gtk::prelude::SettingsExt;

pub fn settings() -> Option<gio::Settings> {
    const SCHEMA: &str = "org.gnome.desktop.interface";
    // Without the schema, GIO would end the program.
    gio::SettingsSchemaSource::default()?.lookup(SCHEMA, true)?;
    Some(gio::Settings::new(SCHEMA))
}

/// Whether other apps are asked to be dark. `None` without the settings of GTK.
pub fn is_dark() -> Option<bool> {
    settings().map(|settings| settings.string("color-scheme") == "prefer-dark")
}

/// The dark mode of apps that ask for it, such as Firefox.
pub fn set_dark(dark: bool) -> Result<(), String> {
    let value = if dark { "prefer-dark" } else { "default" };
    let settings = settings().ok_or("The settings of GTK are not installed")?;
    settings
        .set_string("color-scheme", value)
        .map_err(|error| error.to_string())
}
