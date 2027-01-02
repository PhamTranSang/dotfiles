//! A small form: a question, or something to type, with its buttons.

use gtk::glib;
use gtk::prelude::{BoxExt, Cast, EditableExt, EventControllerExt, IsA, ObjectExt, WidgetExt};

use super::button::action as button;
use super::text::label;
use crate::layout::vbox;

/// A question with a button that cancels and one that goes on.
pub fn confirm(
    question: &str,
    action: &str,
    cancel: impl Fn() + 'static,
    go: impl Fn() + 'static,
) -> gtk::Box {
    let form = form();
    let text = label(question, &[]);
    text.set_wrap(true);
    form.append(&text);
    let go = button(action, go);
    go.add_css_class("danger");
    form.append(&buttons(&[&button("Cancel", cancel), &go]));
    form
}

/// One text entry; Enter or the button sends the text.
pub fn ask(
    entry: &impl IsA<gtk::Editable>,
    action: &str,
    cancel: impl Fn() + 'static,
    send: impl Fn(&str) + Clone + 'static,
) -> gtk::Box {
    let entry = entry.clone().upcast::<gtk::Editable>();
    entry.set_hexpand(true);
    let submit = {
        let entry = entry.downgrade();
        move || {
            if let Some(entry) = entry.upgrade() {
                send(&entry.text());
            }
        }
    };
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed({
        let submit = submit.clone();
        move |_, key, _, _| {
            if matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter) {
                submit();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    });
    entry.add_controller(keys);
    let form = form();
    form.append(&entry);
    form.append(&buttons(&[
        &button("Cancel", cancel),
        &button(action, submit),
    ]));
    form
}

pub fn form() -> gtk::Box {
    let form = vbox(8);
    form.add_css_class("form");
    form
}

pub fn buttons(buttons: &[&gtk::Button]) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_halign(gtk::Align::End);
    for button in buttons {
        row.append(*button);
    }
    row
}
