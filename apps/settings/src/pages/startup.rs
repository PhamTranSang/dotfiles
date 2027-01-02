//! Startup apps page: what sway starts at login.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk::prelude::{AppInfoExt, BoxExt, Cast, WidgetExt};
use gtk::{gio, glib};
use kit_ui::{self as ui, MenuItem, Notice};

use crate::services::startup::{self, Entry};

pub struct Startup {
    pub root: gtk::Box,
    list: gtk::Box,
    notice: Notice,
}

impl Startup {
    pub fn new(notice: &Notice) -> Rc<Self> {
        let root = ui::vbox(8);
        let list = ui::card(&[]);
        let weak: Rc<RefCell<Weak<Self>>> = Rc::default();
        // As the list shows them.
        let apps: Rc<RefCell<Vec<gio::AppInfo>>> = Rc::default();
        let add = ui::menu_picker(
            "Add an app",
            {
                let apps = apps.clone();
                move || {
                    apps.replace(startup::installed());
                    let items = apps.borrow();
                    let items = items.iter().map(|app| MenuItem {
                        name: app.name().into(),
                        icon: app.icon(),
                    });
                    items.collect()
                }
            },
            {
                let weak = weak.clone();
                move |index| {
                    if let (Some(this), Some(app)) =
                        (weak.borrow().upgrade(), apps.borrow().get(index))
                    {
                        this.show(startup::add(app));
                    }
                }
            },
        );
        root.append(&ui::label("Start at login", &["section"]));
        root.append(&list);
        root.append(&add);
        root.append(&ui::label(
            "Changes count from the next login. Task Manager shows everything that Sway starts.",
            &["dim"],
        ));
        let this = Rc::new(Startup {
            root,
            list,
            notice: notice.clone(),
        });
        weak.replace(Rc::downgrade(&this));
        this
    }

    pub fn reload(self: &Rc<Self>) {
        ui::clear(&self.list);
        let apps = gio::AppInfo::all();
        for entry in startup::read() {
            self.list.append(&self.row(entry, &apps));
        }
        if self.list.first_child().is_none() {
            self.list.append(&ui::label("No apps", &["dim"]));
        }
    }

    fn row(self: &Rc<Self>, entry: Entry, apps: &[gio::AppInfo]) -> gtk::Box {
        let app = entry.app(apps);
        let name = app.map_or_else(|| entry.program().to_owned(), |app| app.name().into());
        let icon = ui::app_icon(app.and_then(|app| app.icon()).as_ref(), 24);
        let switch = ui::switch(&name);
        switch.set_active(entry.on);
        switch.connect_active_notify({
            let this = Rc::downgrade(self);
            let entry = entry.clone();
            move |switch| {
                if let Some(this) = this.upgrade() {
                    this.show(entry.switch(switch.is_active()));
                }
            }
        });
        let remove = ui::action("Remove", {
            let (this, entry) = (Rc::downgrade(self), entry.clone());
            move || {
                if let Some(this) = this.upgrade() {
                    this.show(entry.remove());
                }
            }
        });
        let controls = ui::hbox(10, &[remove.upcast_ref(), switch.upcast_ref()]);
        let words = ui::setting(&name, &entry.command, &controls);
        words.set_hexpand(true);
        ui::hbox(12, &[icon.upcast_ref(), words.upcast_ref()])
    }

    /// What came of a change, and the new list.
    fn show(self: &Rc<Self>, result: Result<(), String>) {
        self.notice.report(result);
        // Not from within the signal of a widget that goes away.
        let this = self.clone();
        glib::idle_add_local_once(move || this.reload());
    }
}
