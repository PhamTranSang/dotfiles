//! Starting and stopping services, and the list that follows systemd.

use std::rc::Rc;

use gtk::prelude::{ButtonExt, WidgetExt};
use gtk::{gio, glib};

use super::Window;
use crate::models::row::{Data, Section};
use crate::models::service::{Action, Outcome};
use crate::services::systemd;

impl Window {
    pub(super) fn show_service(&self) {
        let row = self.service_table.selected();
        let data = row.as_ref().map(|row| row.data::<Data>());
        let up = data.as_ref().is_none_or(|data| systemd::is_up(data.state));
        let protected = data.as_ref().and_then(|data| data.protected.as_deref());
        let free = data.is_some() && protected.is_none() && !self.busy.get();
        self.end.set_label(if up { "Stop" } else { "Start" });
        self.end.set_sensitive(free);
        self.end.set_tooltip_text(protected);
        self.restart.set_sensitive(free && up);
        self.restart.set_tooltip_text(protected);
    }

    pub(super) fn change_service(self: &Rc<Self>, action: Action) {
        if let Some(row) = self.service_table.selected() {
            let data = row.data::<Data>();
            self.run_service(data.section, data.name.clone(), action, None);
        }
    }

    fn run_service(
        self: &Rc<Self>,
        section: Section,
        name: String,
        action: Action,
        password: Option<String>,
    ) {
        if self.busy.replace(true) {
            return;
        }
        self.prompt.close();
        self.say(format!("{} {name}\u{2026}", action.doing()));
        self.show_selection();
        // A closed window still lets it finish.
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let work = gio::spawn_blocking({
                let name = name.clone();
                move || systemd::run(section, &name, action, password.as_deref())
            });
            let outcome = work.await;
            let Some(this) = weak.upgrade() else {
                return;
            };
            this.busy.set(false);
            this.service_wait.set(0);
            this.message.take();
            let lead = match outcome {
                Ok(Outcome::Done(remark)) => {
                    this.message.replace(remark);
                    None
                }
                Ok(Outcome::Failed(error)) => {
                    this.message.replace(Some(error));
                    None
                }
                Ok(Outcome::NeedsPassword) => Some(""),
                Ok(Outcome::WrongPassword) => Some("Wrong password. "),
                Err(_) => None,
            };
            if let Some(lead) = lead.filter(|_| this.shell.shows("Services")) {
                let text = format!("{lead}{} {name} needs your password", action.doing());
                let weak = Rc::downgrade(&this);
                this.prompt.ask(&text, move |password| {
                    if let Some(this) = weak.upgrade() {
                        this.run_service(section, name, action, Some(password));
                    }
                });
            }
            this.show_selection();
            this.show_status();
            this.follow_services();
        });
    }

    /// Called every second. Reads the services every third one, while shown.
    pub(super) fn follow_services(self: &Rc<Self>) {
        if !self.shell.shows("Services") {
            return;
        }
        let wait = self.service_wait.get();
        if wait > 0 {
            self.service_wait.set(wait - 1);
            return;
        }
        self.service_wait.set(2);
        let services = self.services.clone();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let services = gio::spawn_blocking(move || {
                let mut services = services.lock().unwrap_or_else(|error| error.into_inner());
                services.list()
            });
            let services = services.await;
            let (Some(this), Ok(services)) = (weak.upgrade(), services) else {
                return;
            };
            if this.pressed.get() {
                this.service_wait.set(0);
                return;
            }
            this.service_rows.borrow_mut().update(services);
            this.service_table.refresh();
            this.show_selection();
            this.show_status();
        });
    }
}
