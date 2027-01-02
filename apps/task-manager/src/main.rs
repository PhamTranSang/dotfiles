//! Task manager with the layout of the one in Windows and the look of Maia.
//!
//! `task-manager` opens the window; a second start brings it back, or closes
//! it when it already has the keyboard.

mod app;
mod format;
mod models;
mod pages;
mod services;

use desktop::sway;
use gtk::glib;
use gtk::prelude::{ApplicationExt, ApplicationExtManual, GtkApplicationExt, GtkWindowExt};

use app::Window;

const ID: &str = "local.dotfiles.TaskManager";

fn main() -> glib::ExitCode {
    desktop::memory::draw_light();
    let app = gtk::Application::builder().application_id(ID).build();
    app.connect_startup(|_| {
        kit_ui::theme::load(&desktop::colors_file());
        desktop::memory::give_back();
    });
    app.connect_activate(|app| match app.active_window() {
        Some(window) if window.is_active() => window.close(),
        Some(window) => {
            window.present();
            sway::focus(ID);
        }
        None => Window::open(app),
    });
    app.run()
}
