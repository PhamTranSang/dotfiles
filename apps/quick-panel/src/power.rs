//! Power menu: one row of tiles in the middle of a dimmed screen.
//!
//! A tile acts at once, without a confirmation.

use std::cell::Cell;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::rc::Rc;

use gtk::prelude::{ApplicationExt, BoxExt, ButtonExt, GtkWindowExt, ObjectExt, WidgetExt};
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};

use kit::ui;

use crate::window;

pub struct Action {
    name: &'static str,
    icon: &'static str,
    text: &'static str,
    key: char,
    /// Run by `sh`, after the menu has closed.
    command: &'static str,
}

const ACTIONS: [Action; 6] = [
    Action {
        name: "lock",
        icon: "\u{f033e}",
        text: "Lock",
        key: 'l',
        command: "exec ~/.config/sway/scripts/fun-lock",
    },
    Action {
        name: "logout",
        icon: "\u{f0343}",
        text: "Log out",
        key: 'e',
        command: "exec swaymsg exit",
    },
    Action {
        name: "suspend",
        icon: "\u{f0594}",
        text: "Suspend",
        key: 'u',
        command: "exec systemctl suspend",
    },
    Action {
        name: "hibernate",
        icon: "\u{f0717}",
        text: "Hibernate",
        key: 'h',
        command: "exec systemctl hibernate",
    },
    Action {
        name: "restart",
        icon: "\u{f0709}",
        text: "Restart",
        key: 'r',
        command: "exec systemctl reboot",
    },
    Action {
        name: "shutdown",
        icon: "\u{f0425}",
        text: "Shut down",
        key: 's',
        command: "exec systemctl poweroff",
    },
];

pub type Chosen = Rc<Cell<Option<&'static Action>>>;

/// Call this when the menu has closed.
pub fn act(action: &Action) {
    // Its own process group, so the lock screen outlives this process.
    let child = Command::new("sh")
        .args(["-c", action.command])
        .process_group(0)
        .spawn();
    if let Err(error) = child {
        eprintln!("quick-panel: cannot {}: {error}", action.name);
    }
}

pub fn open(app: &gtk::Application, chosen: &Chosen) {
    let can_hibernate = can_hibernate();
    let actions: Vec<&'static Action> = ACTIONS
        .iter()
        .filter(|action| action.name != "hibernate" || can_hibernate)
        .collect();
    let choose = {
        let (app, chosen) = (app.clone(), chosen.clone());
        move |action: &'static Action| {
            // Only the first choice counts.
            if chosen.get().is_none() {
                chosen.set(Some(action));
                app.quit();
            }
        }
    };

    let row = row(&actions, &choose);

    let main = dimmed(app, None, KeyboardMode::Exclusive);
    main.set_child(Some(&row));
    let click = gtk::GestureClick::new();
    click.connect_pressed({
        let (app, main) = (app.clone(), main.clone());
        move |_, _, x, y| {
            let inside = main
                .pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|hit| hit == row || hit.is_ancestor(&row));
            if !inside {
                app.quit();
            }
        }
    });
    main.add_controller(click);

    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed({
        let app = app.clone();
        move |_, key, _, modifiers| {
            if key == gdk::Key::Escape {
                app.quit();
                return glib::Propagation::Stop;
            }
            let held = gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SUPER_MASK;
            let letter = key.to_lower().to_unicode();
            match actions.iter().find(|action| Some(action.key) == letter) {
                Some(action) if !modifiers.intersects(held) => {
                    choose(action);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        }
    });
    main.add_controller(keys);

    window::present(app, &main, {
        let app = app.clone();
        move |monitor| dimmed(&app, Some(monitor), KeyboardMode::None)
    });
}

/// The tiles. `choose` gets the one that is pressed.
fn row(
    actions: &[&'static Action],
    choose: &(impl Fn(&'static Action) + Clone + 'static),
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    row.set_halign(gtk::Align::Center);
    row.set_valign(gtk::Align::Center);
    for &action in actions {
        let choose = choose.clone();
        row.append(&tile(action, move || choose(action)));
    }
    row
}

/// Looks like the menu and does nothing.
pub fn sample() -> gtk::Box {
    row(&ACTIONS.each_ref(), &|_| {})
}

/// A dark window that also covers waybar.
fn dimmed(
    app: &gtk::Application,
    monitor: Option<&gdk::Monitor>,
    keyboard: KeyboardMode,
) -> gtk::ApplicationWindow {
    let window = window::overlay(app, monitor, keyboard);
    window.set_layer(Layer::Overlay);
    window.set_exclusive_zone(-1);
    window.add_css_class("dimmed");
    window
}

fn tile(action: &Action, on_click: impl Fn() + 'static) -> gtk::Button {
    let content = ui::vbox(8);
    content.set_valign(gtk::Align::Center);
    for (text, class) in [
        (action.icon, "glyph"),
        (action.text, "name"),
        (&*action.key.to_uppercase().to_string(), "key"),
    ] {
        let label = ui::label(text, &[class]);
        label.set_xalign(0.5);
        content.append(&label);
    }
    let button = gtk::Button::builder()
        .child(&content)
        .css_classes(["tile", action.name])
        .build();
    button.connect_clicked(move |_| on_click());
    // Mouse and keyboard share one highlight.
    let hover = gtk::EventControllerMotion::new();
    hover.connect_enter({
        let button = button.downgrade();
        move |_, _, _| {
            if let Some(button) = button.upgrade() {
                button.grab_focus();
            }
        }
    });
    button.add_controller(hover);
    button
}

/// Hibernation needs swap and a resume device; logind knows if it can work.
fn can_hibernate() -> bool {
    let reply = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            "CanHibernate",
            None,
            None,
            gio::DBusCallFlags::NONE,
            500,
            gio::Cancellable::NONE,
        )
    });
    reply
        .ok()
        .and_then(|reply| reply.get::<(String,)>())
        .is_some_and(|(answer,)| answer == "yes" || answer == "challenge")
}
