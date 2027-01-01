//! Login screen for greetd, with the look of `lock-screen`. Runs as the
//! user `greeter` in a sway of its own, see `greeter` and `sway.conf`.

mod greetd;

use std::cell::RefCell;
use std::ffi::OsStr;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::{
    BoxExt, ButtonExt, CastNone, DisplayExt, EventControllerExt, GtkWindowExt, ListModelExt,
    ListModelExtManual, MonitorExt, WidgetExt,
};
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use lock_screen::view::{Options, Screen, Stage};

/// Icon, name and the systemctl command of each power button.
const POWER: [(&str, &str, &str); 3] = [
    ("\u{f0594}", "Suspend", "suspend"),
    ("\u{f0709}", "Restart", "reboot"),
    ("\u{f0425}", "Shut down", "poweroff"),
];

struct Login {
    stage: Rc<Stage>,
    windows: RefCell<Vec<Window>>,
}

#[derive(Clone)]
struct Window {
    monitor: gdk::Monitor,
    window: gtk::Window,
    screen: Rc<Screen>,
}

fn main() -> ExitCode {
    if let Err(error) = gtk::init() {
        eprintln!("login-screen: {error}");
        return ExitCode::FAILURE;
    }
    let Ok(user) = std::env::var("LOGIN_USER") else {
        eprintln!("login-screen: LOGIN_USER is not set");
        return ExitCode::FAILURE;
    };
    let display = gdk::Display::default().expect("GTK has a display after init");
    if !gtk4_layer_shell::is_supported() {
        eprintln!("login-screen: the compositor has no layer shell");
        return ExitCode::FAILURE;
    }
    let files = match std::env::current_exe() {
        Ok(program) => program.with_file_name(""),
        Err(error) => {
            eprintln!("login-screen: {error}");
            return ExitCode::FAILURE;
        }
    };

    let main_loop = glib::MainLoop::new(None, false);
    let session = files.join("session");
    let login = Rc::new(Login {
        stage: Stage::new(Options {
            user: user.clone(),
            pictures: files,
            button: "Log in",
            hint: "Click to log in here",
            note: "",
            pauses: false,
            check: Arc::new(move |password| greetd::log_in(&user, password, &session)),
            done: Box::new({
                let main_loop = main_loop.clone();
                move || main_loop.quit()
            }),
        }),
        windows: RefCell::default(),
    });
    let monitors = display.monitors();
    login.follow(&monitors);
    monitors.connect_items_changed(move |monitors, _, _, _| login.follow(monitors));

    // Only a login ends the loop; greetd waits for the end of this process.
    main_loop.run();
    ExitCode::SUCCESS
}

impl Login {
    /// One window for each monitor, and the form on one of them.
    fn follow(self: &Rc<Self>, monitors: &gio::ListModel) {
        let monitors: Vec<gdk::Monitor> = monitors.iter().flatten().collect();
        self.windows.borrow_mut().retain(|shown| {
            let stays = monitors.contains(&shown.monitor);
            if !stays {
                shown.window.destroy();
            }
            stays
        });
        for monitor in monitors {
            if !self.windows.borrow().iter().any(|w| w.monitor == monitor) {
                let window = self.add_window(monitor);
                self.windows.borrow_mut().push(window);
            }
        }
        let windows = self.windows.borrow().clone();
        if !windows.iter().any(|shown| shown.screen.is_open()) {
            // The first in the layout.
            let first = windows.iter().min_by_key(|shown| {
                let place = shown.monitor.geometry();
                (place.y(), place.x())
            });
            if let Some(first) = first {
                self.move_form(&first.window);
            }
        }
    }

    fn add_window(self: &Rc<Self>, monitor: gdk::Monitor) -> Window {
        let (window, screen) = self.stage.add_screen(&monitor);
        window.init_layer_shell();
        window.set_namespace(Some("login-screen"));
        window.set_layer(Layer::Overlay);
        window.set_monitor(Some(&monitor));
        window.set_exclusive_zone(-1);
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            window.set_anchor(edge, true);
        }
        screen.overlay.add_overlay(&power_buttons(&screen));

        let click = gtk::GestureClick::new();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        click.connect_pressed({
            let login = Rc::downgrade(self);
            move |gesture, _, _, _| {
                let window = gesture.widget().and_downcast::<gtk::Window>();
                if let (Some(login), Some(window)) = (login.upgrade(), window) {
                    login.move_form(&window);
                }
            }
        });
        window.add_controller(click);
        window.present();
        Window {
            monitor,
            window,
            screen,
        }
    }

    /// Puts the form and the keyboard on the monitor of `target`.
    fn move_form(&self, target: &gtk::Window) {
        if self.stage.is_checking() {
            return;
        }
        for shown in self.windows.borrow().iter() {
            if shown.window != *target {
                shown.window.set_keyboard_mode(KeyboardMode::None);
                shown.screen.hide_form();
            } else if !shown.screen.is_open() {
                shown.window.set_keyboard_mode(KeyboardMode::Exclusive);
                shown.screen.show_form();
            }
        }
    }
}

/// They act at once, like the power menu of the desktop.
fn power_buttons(screen: &Rc<Screen>) -> gtk::Box {
    let buttons = gtk::Box::builder()
        .name("power")
        .halign(gtk::Align::End)
        .valign(gtk::Align::End)
        .build();
    for (icon, name, command) in POWER {
        let button = gtk::Button::with_label(&format!("{icon}  {name}"));
        // The keyboard stays with the password: a space must not press this.
        button.set_focus_on_click(false);
        let screen = Rc::downgrade(screen);
        button.connect_clicked(move |_| {
            let screen = screen.clone();
            glib::spawn_future_local(async move {
                if let Err(error) = systemctl(command).await
                    && let Some(screen) = screen.upgrade()
                {
                    screen.reject(&error);
                }
            });
        });
        buttons.append(&button);
    }
    buttons
}

async fn systemctl(command: &str) -> Result<(), String> {
    let arguments = ["systemctl", "--no-ask-password", command].map(OsStr::new);
    let process = gio::Subprocess::newv(&arguments, gio::SubprocessFlags::STDERR_PIPE)
        .map_err(|error| error.to_string())?;
    let (_, errors) = process
        .communicate_utf8_future(None)
        .await
        .map_err(|error| error.to_string())?;
    if process.is_successful() {
        return Ok(());
    }
    let errors = errors.unwrap_or_default();
    Err(errors.lines().next().unwrap_or("systemctl failed").into())
}
