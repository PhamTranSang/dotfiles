//! Windows over all others: a panel that closes with a click beside it, and a
//! screen that dims everything else. They need a compositor with layer-shell.

use std::cell::Cell;

use gtk::prelude::{
    ApplicationExt, Cast, DisplayExt, GtkWindowExt, IsA, ListModelExtManual, NativeExt, SurfaceExt,
    WidgetExt,
};
use gtk::{gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use super::scroll;

/// Opens the popups of an app that ends with them.
#[derive(Clone)]
pub struct Popups {
    app: gtk::Application,
    /// Tells the windows from others in the config of the compositor.
    namespace: &'static str,
}

#[derive(Clone, Copy)]
enum Look {
    /// What is below it stays visible.
    Clear,
    Dimmed,
}

impl Popups {
    pub fn new(app: &gtk::Application, namespace: &'static str) -> Self {
        Popups {
            app: app.clone(),
            namespace,
        }
    }

    /// Shows `child` over the screen. Escape closes the app, and so does a click
    /// anywhere else while `may_close` allows it.
    pub fn open(
        &self,
        child: &impl IsA<gtk::Widget>,
        may_close: impl Fn() -> bool + 'static,
    ) -> gtk::ApplicationWindow {
        self.show(Look::Clear, child, may_close, |_| false)
    }

    /// Shows only `child` and darkens the rest, also bars. `on_letter` gets the
    /// keys that are pressed without Ctrl, Alt or Super, and says whether it
    /// used them.
    pub fn open_dimmed(
        &self,
        child: &impl IsA<gtk::Widget>,
        on_letter: impl Fn(char) -> bool + 'static,
    ) -> gtk::ApplicationWindow {
        self.show(Look::Dimmed, child, || true, on_letter)
    }

    fn show(
        &self,
        look: Look,
        child: &impl IsA<gtk::Widget>,
        may_close: impl Fn() -> bool + 'static,
        on_letter: impl Fn(char) -> bool + 'static,
    ) -> gtk::ApplicationWindow {
        // The window fills the screen to get the clicks outside of `child`.
        let window = self.window(look, None, KeyboardMode::Exclusive);
        window.set_child(Some(child));
        let click = gtk::GestureClick::new();
        click.connect_pressed({
            let (app, window) = (self.app.clone(), window.clone());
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
            let app = self.app.clone();
            move |_, key, _, modifiers| {
                if key == gdk::Key::Escape {
                    app.quit();
                    return glib::Propagation::Stop;
                }
                let held = gdk::ModifierType::CONTROL_MASK
                    | gdk::ModifierType::ALT_MASK
                    | gdk::ModifierType::SUPER_MASK;
                let letter = key.to_lower().to_unicode();
                match letter.filter(|_| !modifiers.intersects(held)) {
                    Some(letter) if on_letter(letter) => glib::Propagation::Stop,
                    _ => glib::Propagation::Proceed,
                }
            }
        });
        window.add_controller(keys);
        window.present();
        self.cover_others(look, &window);
        window
    }

    fn window(
        &self,
        look: Look,
        monitor: Option<&gdk::Monitor>,
        keyboard: KeyboardMode,
    ) -> gtk::ApplicationWindow {
        let window = gtk::ApplicationWindow::new(&self.app);
        window.init_layer_shell();
        window.set_namespace(Some(self.namespace));
        window.set_layer(Layer::Top);
        window.set_keyboard_mode(keyboard);
        window.set_monitor(monitor);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.add_css_class("popup");
        if let Look::Dimmed = look {
            window.set_layer(Layer::Overlay);
            window.set_exclusive_zone(-1);
            window.add_css_class("dimmed");
        }
        window
    }

    /// Puts an empty window on every other monitor that closes the app when
    /// clicked.
    fn cover_others(&self, look: Look, window: &gtk::ApplicationWindow) {
        // The compositor picks the monitor; cover the others once it is known.
        let Some(surface) = window.surface() else {
            return;
        };
        let this = self.clone();
        let covered = Cell::new(false);
        surface.connect_enter_monitor(move |surface, own| {
            if covered.replace(true) {
                return;
            }
            let monitors = surface.display().monitors();
            for monitor in monitors.iter::<gdk::Monitor>().flatten() {
                if monitor != *own {
                    let window = this.window(look, Some(&monitor), KeyboardMode::None);
                    if let Look::Clear = look {
                        window.add_css_class("cover");
                    }
                    let click = gtk::GestureClick::new();
                    click.connect_pressed({
                        let app = this.app.clone();
                        move |_, _, _, _| app.quit()
                    });
                    window.add_controller(click);
                    window.present();
                }
            }
        });
    }
}

/// The box of a popup, below a bar at the top of the screen.
pub fn panel(content: &gtk::Box) {
    content.add_css_class("panel");
    content.set_valign(gtk::Align::Start);
    content.set_margin_top(8);
}

/// A panel at the right edge. It scrolls when the screen is too low.
pub fn side_panel(content: &gtk::Box, width: i32) -> gtk::ScrolledWindow {
    let panel = scroll(content);
    panel.set_propagate_natural_height(true);
    panel.add_css_class("panel");
    panel.set_width_request(width);
    panel.set_halign(gtk::Align::End);
    panel.set_valign(gtk::Align::Start);
    panel.set_margin_top(8);
    panel.set_margin_bottom(8);
    panel.set_margin_end(8);
    panel
}

/// Measures the content of a panel without showing it, so that its fonts are
/// loaded before the first one opens.
pub fn warm_up(content: &impl IsA<gtk::Widget>) {
    let window = gtk::Window::new();
    window.add_css_class("panel");
    window.set_child(Some(content));
    window.measure(gtk::Orientation::Horizontal, -1);
    window.destroy();
}
