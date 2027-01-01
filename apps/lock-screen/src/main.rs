//! Lock screen for sway: Pacman plays by himself until a key brings up the
//! password form. Started by `sway/scripts/fun-lock`.
//!
//! The compositor keeps the screen locked until `Instance::unlock`, also when
//! this process dies, so a crash never opens the session.

mod auth;

use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::{DisplayExt, EventControllerExt, WidgetExt};
use gtk::{gdk, glib};
use gtk4_session_lock::Instance;
use lock_screen::view::{Options, Stage};

fn main() -> ExitCode {
    if let Err(error) = gtk::init() {
        eprintln!("lock-screen: {error}");
        return ExitCode::FAILURE;
    }
    if !gtk4_session_lock::is_supported() {
        eprintln!("lock-screen: the compositor cannot lock the session");
        return ExitCode::FAILURE;
    }

    let instance = Instance::new();
    let main_loop = glib::MainLoop::new(None, false);
    let stage = Stage::new(Options {
        user: glib::user_name().to_string_lossy().into_owned(),
        pictures: glib::user_config_dir().join("sway/backgrounds"),
        button: "Unlock",
        hint: "Press any key to unlock",
        note: "Esc to go back",
        pauses: true,
        check: Arc::new(auth::check),
        done: Box::new({
            let (instance, main_loop) = (instance.clone(), main_loop.clone());
            move || {
                instance.unlock();
                // The compositor must get the request before this process ends.
                if let Some(display) = gdk::Display::default() {
                    display.sync();
                }
                main_loop.quit();
            }
        }),
    });
    instance.connect_monitor(move |instance, monitor| {
        let window = add_screen(&stage, monitor);
        instance.assign_window_to_monitor(&window, monitor);
    });
    // Such as when another locker is active.
    instance.connect_failed(|_| {
        eprintln!("lock-screen: the compositor refused the lock");
        std::process::exit(1);
    });
    if !instance.lock() {
        eprintln!("lock-screen: cannot lock the session");
        return ExitCode::FAILURE;
    }

    // Only the right password ends the loop. After any other end of this
    // process, fun-lock starts gtklock.
    main_loop.run();
    ExitCode::SUCCESS
}

fn add_screen(stage: &Rc<Stage>, monitor: &gdk::Monitor) -> gtk::Window {
    let (window, screen) = stage.add_screen(monitor);
    let weak = (Rc::downgrade(stage), Rc::downgrade(&screen));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        let (Some(stage), Some(screen)) = (weak.0.upgrade(), weak.1.upgrade()) else {
            return glib::Propagation::Proceed;
        };
        if !screen.is_open() {
            screen.show_form();
        } else if key == gdk::Key::Escape && !stage.is_checking() {
            screen.hide_form();
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
    window.add_controller(keys);
    window
}
