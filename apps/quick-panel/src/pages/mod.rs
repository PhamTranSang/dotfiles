//! The menus. Each puts components of `kit-ui` together.

pub mod calendar;
pub mod panel;
pub mod power;

use kit_ui::Popups;

fn popups(app: &gtk::Application) -> Popups {
    Popups::new(app, "quick-panel")
}
