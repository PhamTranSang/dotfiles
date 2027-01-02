//! Quick settings panel, calendar, and power menu for waybar.
//!
//! `quick-panel [panel | calendar | power]` opens a menu, or closes it when it
//! is already open. Another open menu makes way.
//! `quick-panel hidden` waits without a window, so that the next menu opens at
//! once; sway starts it at login. When a menu closes, the process starts again
//! like this, so nothing of that menu stays behind.
//! `quick-panel bluetooth-status` prints waybar JSON on every Bluetooth change.

mod pages;
mod services;

use std::cell::{Cell, RefCell};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};
use std::rc::Rc;

use gtk::prelude::{
    ActionGroupExt, ActionMapExt, ApplicationExt, ApplicationExtManual, BoxExt, ObjectExt,
};
use gtk::{gio, glib};

use devices::Audio;
use kit_ui as ui;

use pages::{calendar, panel, power};
use services::power::act;
use services::status;

const MENUS: [&str; 3] = ["panel", "calendar", "power"];

/// A process opens one menu in its life.
#[derive(Default)]
struct State {
    menu: Cell<Option<&'static str>>,
    /// Was asked for while `menu` was open.
    next: Cell<Option<&'static str>>,
    audio: RefCell<Option<Rc<Audio>>>,
    chosen: power::Chosen,
}

fn main() -> ExitCode {
    desktop::memory::draw_light();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let menu = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Some(MENUS[0]),
        ["hidden"] => None,
        ["bluetooth-status"] => return status::run(),
        [name] if MENUS.contains(&name) => Some(name),
        _ => {
            eprintln!("Usage: quick-panel [panel | calendar | power | hidden | bluetooth-status]");
            return ExitCode::from(2);
        }
    };
    let state = match run(menu) {
        Ok(state) => state,
        Err(error) => {
            eprintln!("quick-panel: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(action) = state.chosen.get() {
        act(action);
    }
    if state.menu.get().is_none() {
        // Another process waits already.
        return ExitCode::SUCCESS;
    }
    // This frees the name on the bus, which the new process takes. By path, as an
    // update may have replaced the file.
    let program = std::env::args_os().next().unwrap_or_default();
    let error = Command::new("setsid")
        .arg("-f")
        .arg(program)
        .arg(state.next.get().unwrap_or("hidden"))
        .exec();
    eprintln!("quick-panel: cannot start again: {error}");
    ExitCode::FAILURE
}

/// Opens `menu`, in the process that waits if there is one, and returns when
/// it has closed.
fn run(menu: Option<&str>) -> Result<Rc<State>, glib::Error> {
    let app = gtk::Application::builder()
        .application_id("local.dotfiles.QuickPanel")
        .build();
    let state = Rc::new(State::default());
    app.connect_startup(|_| ui::theme::load(&desktop::colors_file()));
    // The menus are actions, so that a click needs no second GTK: see
    // waybar/scripts/quick-panel.
    app.connect_activate(|_| {});
    for menu in MENUS {
        let action = gio::SimpleAction::new(menu, None);
        action.connect_activate({
            let (app, state) = (app.downgrade(), state.clone());
            move |_, _| {
                if let Some(app) = app.upgrade() {
                    toggle(&app, &state, menu);
                }
            }
        });
        app.add_action(&action);
    }
    app.register(gio::Cancellable::NONE)?;
    if let Some(menu) = menu {
        app.activate_action(menu, None);
    }
    app.connect_shutdown({
        let state = state.clone();
        move |_| {
            if let Some(audio) = state.audio.take() {
                audio.stop();
            }
        }
    });
    // Another process does it all when it is there; `run` then returns at once.
    let _wait = (!app.is_remote()).then(|| app.hold());
    if menu.is_none() && !app.is_remote() {
        load_fonts();
    }
    app.run_with_args::<&str>(&[]);
    Ok(state)
}

/// Finding the font for a new size or weight takes some milliseconds: do it
/// before the first click.
fn load_fonts() {
    let all = ui::vbox(0);
    for class in ["icon", "dim"] {
        all.append(&ui::label("\u{f057e} a", &[class]));
    }
    all.append(&calendar::build().0);
    all.append(&power::sample());
    ui::warm_up(&all);
}

fn toggle(app: &gtk::Application, state: &State, menu: &'static str) {
    if let Some(open) = state.menu.get() {
        state.next.set((open != menu).then_some(menu));
        app.quit();
        return;
    }
    state.menu.set(Some(menu));
    match menu {
        "calendar" => calendar::open(app),
        "power" => power::open(app, &state.chosen),
        _ => {
            state.audio.replace(Some(panel::open(app)));
        }
    }
}
