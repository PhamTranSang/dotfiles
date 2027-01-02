//! What the apps share and `kit-ui` must not know: that they run in this
//! desktop, with Sway and the colors that the app Settings writes.

pub mod memory;
pub mod sway;

use std::path::PathBuf;

/// The colors of all apps, for `kit_ui::theme`.
pub fn colors_file() -> PathBuf {
    gtk::glib::user_config_dir().join("sway/colors.css")
}
