//! Full-screen layer windows shared by the panel, the calendar, and the power menu.

use std::cell::Cell;

use gtk::prelude::{
    ApplicationExt, Cast, DisplayExt, GtkWindowExt, IsA, ListModelExtManual, NativeExt, SurfaceExt,
    WidgetExt,
};
use gtk::{gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

pub fn load_css() {
    kit::theme::load(&[devices::STYLE, include_str!("style.css")].concat());
}

pub fn overlay(
    app: &gtk::Application,
    monitor: Option<&gdk::Monitor>,
    keyboard: KeyboardMode,
) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::new(app);
    window.init_layer_shell();
    window.set_namespace(Some("quick-panel"));
    window.set_layer(Layer::Top);
    window.set_keyboard_mode(keyboard);
    window.set_monitor(monitor);
    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        window.set_anchor(edge, true);
    }
    window
}

/// Shows `child` over the screen. Escape closes the application, and so does a
/// click anywhere else while `may_close` allows it.
pub fn popup(
    app: &gtk::Application,
    child: &impl IsA<gtk::Widget>,
    may_close: impl Fn() -> bool + 'static,
) -> gtk::ApplicationWindow {
    // The window fills the screen to get the clicks outside of `child`.
    let window = overlay(app, None, KeyboardMode::Exclusive);
    window.set_child(Some(child));
    let click = gtk::GestureClick::new();
    click.connect_pressed({
        let (app, window) = (app.clone(), window.clone());
        let child = child.clone().upcast::<gtk::Widget>();
        move |_, _, x, y| {
            let inside = window
                .pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|hit| hit == child || hit.is_ancestor(&child));
            if !inside && may_close() {
                app.quit();
            }
        }
    });
    window.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed({
        let app = app.clone();
        move |_, key, _, _| {
            if key == gdk::Key::Escape {
                app.quit();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);

    present(app, &window, {
        let app = app.clone();
        move |monitor| {
            let cover = overlay(&app, Some(monitor), KeyboardMode::None);
            cover.add_css_class("cover");
            cover
        }
    });
    window
}

/// Shows `window`, then covers every other monitor with an empty window from
/// `cover` that closes the application when clicked.
pub fn present(
    app: &gtk::Application,
    window: &gtk::ApplicationWindow,
    cover: impl Fn(&gdk::Monitor) -> gtk::ApplicationWindow + 'static,
) {
    window.present();
    // The compositor picks the monitor; cover the others once it is known.
    let Some(surface) = window.surface() else {
        return;
    };
    let app = app.clone();
    let covered = Cell::new(false);
    surface.connect_enter_monitor(move |surface, own| {
        if covered.replace(true) {
            return;
        }
        let monitors = surface.display().monitors();
        for monitor in monitors.iter::<gdk::Monitor>().flatten() {
            if monitor != *own {
                let window = cover(&monitor);
                let click = gtk::GestureClick::new();
                click.connect_pressed({
                    let app = app.clone();
                    move |_, _, _, _| app.quit()
                });
                window.add_controller(click);
                window.present();
            }
        }
    });
}
