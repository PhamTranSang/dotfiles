//! A question between the title and the page, see `Shell::add_below_title`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::{ButtonExt, Cast, EditableExt, WidgetExt};

use super::button::{Kind, button};
use super::entry::password;
use crate::layout::hbox;

type Then = Box<dyn FnOnce(String)>;

/// The bar for a question and its buttons. Hidden at first.
pub fn prompt(children: &[&gtk::Widget]) -> gtk::Box {
    let bar = hbox(8, children);
    bar.add_css_class("prompt");
    bar.set_visible(false);
    bar
}

/// Asks for a password.
pub struct PasswordPrompt {
    pub bar: gtk::Box,
    text: gtk::Label,
    entry: gtk::PasswordEntry,
    then: RefCell<Option<Then>>,
}

impl PasswordPrompt {
    pub fn new() -> Rc<Self> {
        let text = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .build();
        let entry = password();
        entry.set_width_request(200);
        let go = button("Continue", Kind::Primary);
        let cancel = button("Cancel", Kind::Action);
        let bar = prompt(&[
            text.upcast_ref(),
            entry.upcast_ref(),
            cancel.upcast_ref(),
            go.upcast_ref(),
        ]);
        let this = Rc::new(PasswordPrompt {
            bar,
            text,
            entry,
            then: RefCell::default(),
        });
        let weak = Rc::downgrade(&this);
        let submit = move || {
            if let Some(this) = weak.upgrade() {
                this.submit();
            }
        };
        this.entry.connect_activate({
            let submit = submit.clone();
            move |_| submit()
        });
        go.connect_clicked(move |_| submit());
        let weak = Rc::downgrade(&this);
        cancel.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.close();
            }
        });
        this
    }

    pub fn ask(&self, text: &str, then: impl FnOnce(String) + 'static) {
        self.text.set_label(text);
        self.entry.set_text("");
        self.then.replace(Some(Box::new(then)));
        self.bar.set_visible(true);
        self.entry.grab_focus();
    }

    fn submit(&self) {
        let password = self.entry.text();
        if password.is_empty() {
            return;
        }
        let then = self.then.take();
        self.close();
        if let Some(then) = then {
            then(password.into());
        }
    }

    pub fn is_open(&self) -> bool {
        self.bar.is_visible()
    }

    pub fn close(&self) {
        self.entry.set_text("");
        self.then.take();
        self.bar.set_visible(false);
    }
}
