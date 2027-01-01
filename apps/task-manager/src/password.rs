//! Asks for the password below the title, for what only root may do.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, EditableExt, WidgetExt};

type Then = Box<dyn FnOnce(String)>;

pub struct Prompt {
    pub bar: gtk::Box,
    text: gtk::Label,
    entry: gtk::PasswordEntry,
    then: RefCell<Option<Then>>,
}

impl Prompt {
    pub fn new() -> Rc<Self> {
        let text = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .build();
        let entry = gtk::PasswordEntry::builder()
            .placeholder_text("Password")
            .width_request(200)
            .build();
        let go = gtk::Button::builder()
            .label("Continue")
            .css_classes(["primary"])
            .build();
        let cancel = gtk::Button::builder()
            .label("Cancel")
            .css_classes(["action"])
            .build();
        let bar = gtk::Box::builder()
            .spacing(8)
            .css_classes(["prompt"])
            .visible(false)
            .build();
        bar.append(&text);
        bar.append(&entry);
        bar.append(&cancel);
        bar.append(&go);
        let this = Rc::new(Prompt {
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
