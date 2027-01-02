//! The settings of this desktop: a window with a page for each topic.
//!
//! `settings [PAGE]` opens it. A second start shows the page in the window that
//! is open. `settings restore` makes what is not in the repo, on a new machine.

mod app;
mod pages;
mod services;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use gtk::prelude::{ApplicationCommandLineExt, ApplicationExt, ApplicationExtManual, GtkWindowExt};
use gtk::{gio, glib};

use app::{App, PAGES};
use services::{cursor, themes};

const ID: &str = "local.dotfiles.Settings";

fn main() -> ExitCode {
    desktop::memory::draw_light();
    let page = std::env::args().nth(1).unwrap_or_default();
    if page == "restore" {
        return match themes::write().and_then(|()| cursor::restore()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("settings: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if !page.is_empty() && !PAGES.iter().any(|known| known.name == page) {
        let names = PAGES.map(|page| page.name).join(" | ");
        eprintln!("Usage: settings [{names}]");
        return ExitCode::from(2);
    }
    let app = gtk::Application::builder()
        .application_id(ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let settings: Rc<RefCell<Option<App>>> = Rc::default();
    app.connect_startup(|_| {
        kit_ui::theme::load(&desktop::colors_file());
        desktop::memory::give_back();
    });
    app.connect_command_line({
        let settings = settings.clone();
        move |app, command| {
            let page = command.arguments().into_iter().nth(1);
            let page = page.and_then(|page| page.into_string().ok());
            let mut settings = settings.borrow_mut();
            let running = settings.is_some();
            let settings = settings.get_or_insert_with(|| App::open(app));
            // Without a name an open window stays where it is.
            let start = if running { "" } else { PAGES[0].name };
            settings.shell.select(page.as_deref().unwrap_or(start));
            settings.shell.window.present();
            if running {
                desktop::sway::focus(ID);
            }
            glib::ExitCode::SUCCESS
        }
    });
    app.connect_shutdown(move |_| {
        if let Some(settings) = settings.take() {
            settings.stop();
        }
    });
    if app.run() == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
