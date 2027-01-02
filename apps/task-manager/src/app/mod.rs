//! The window around the pages: the keys, and what the buttons do. The numbers
//! come from `services`.

mod service_control;
mod updates;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use desktop::sway;
use gtk::prelude::{
    BoxExt, ButtonExt, Cast, EditableExt, EventControllerExt, GtkWindowExt, WidgetExt,
};
use gtk::{gdk, glib};
use kit_ui::{self as ui, Kind, List, Meter, Page, PasswordPrompt, Row, Shell, Table};
use rustix::process::Signal;

use crate::models::process::{App, Entry, Id, Process};
use crate::models::row::Data;
use crate::models::service::{Action, Key};
use crate::models::startup::Start;
use crate::pages::performance::Performance;
use crate::pages::processes::AppRows;
use crate::pages::{details, processes, rows, services, startup as startup_page};
use crate::services::systemd::{self, Services};
use crate::services::{apps, end, startup};

const PAGES: [Page; 5] = [
    page("Processes", "\u{f0279}"),
    page("Performance", "\u{f0430}"),
    page("Details", "\u{f04eb}"),
    page("Services", "\u{f0493}"),
    page("Startup apps", "\u{f0425}"),
];

const fn page(name: &'static str, icon: &'static str) -> Page {
    Page {
        name,
        icon,
        title: name,
    }
}

pub struct Window {
    shell: Rc<Shell>,
    search: gtk::SearchEntry,
    restart: gtk::Button,
    end: gtk::Button,
    prompt: Rc<PasswordPrompt>,
    status: gtk::Label,
    uptime: gtk::Label,
    meters: [Meter; 3],
    app_rows: RefCell<AppRows>,
    process_rows: RefCell<List<Id, Data>>,
    app_table: Table<Data>,
    process_table: Table<Data>,
    /// Of the last second, with the threads of the kernel.
    processes: RefCell<Vec<Process>>,
    apps: RefCell<Vec<App>>,
    services: std::sync::Arc<std::sync::Mutex<Services>>,
    service_rows: RefCell<List<Key, Data>>,
    service_table: Table<Data>,
    /// The seconds until the list of services is read again.
    service_wait: Cell<u32>,
    /// A service is being started or stopped.
    busy: Cell<bool>,
    starts: RefCell<Vec<Start>>,
    start_rows: RefCell<List<String, Data>>,
    start_table: Table<Data>,
    entries: std::sync::Arc<Vec<Entry>>,
    performance: Performance,
    /// News of the last action, above all what it could not do.
    message: RefCell<Option<String>>,
    pressed: Rc<Cell<bool>>,
}

impl Window {
    pub fn open(app: &gtk::Application) {
        let app_rows = AppRows::default();
        let process_rows = List::default();
        let app_table = processes::table(&app_rows.apps.store);
        let process_table = details::table(&process_rows.store);
        let service_rows = List::default();
        let service_table = services::table(&service_rows.store);
        let start_rows = List::default();
        let start_table = startup_page::table(&start_rows.store);
        let performance = Performance::new();
        let shell = Shell::new(app, "Task Manager", (1100, 700), &PAGES);
        shell.add("Processes", &app_table.root);
        shell.add("Performance", &performance.charts.root);
        shell.add("Details", &process_table.root);
        shell.add("Services", &service_table.root);
        shell.add("Startup apps", &start_table.root);
        let usage = ui::label("Usage", &["section"]);
        shell.side.append(&usage);
        let meters =
            [("CPU", "accent"), ("Memory", "blue"), ("Disk", "green")].map(|(name, color)| {
                let meter = Meter::new(name, color);
                shell.side.append(&meter.root);
                meter
            });

        let search = ui::search();
        search.set_width_request(270);
        let restart = ui::button("Restart", Kind::Action);
        let end = ui::button("End task", Kind::Primary);
        let prompt = PasswordPrompt::new();
        shell.tools.append(&search);
        shell.tools.append(&restart);
        shell.tools.append(&end);
        shell.add_below_title(&prompt.bar);
        let status = ui::wide_label("", &["dim"]);
        let uptime = ui::label("", &["dim"]);
        shell.set_foot(&[status.upcast_ref(), uptime.upcast_ref()]);
        // Typing anywhere filters.
        search.set_key_capture_widget(Some(&shell.window));
        let this = Rc::new(Window {
            pressed: ui::watch_press(&shell.window),
            shell,
            search,
            restart,
            end,
            prompt,
            status,
            uptime,
            meters,
            app_rows: RefCell::new(app_rows),
            process_rows: RefCell::new(process_rows),
            app_table,
            process_table,
            processes: RefCell::default(),
            apps: RefCell::default(),
            services: std::sync::Arc::default(),
            service_rows: RefCell::new(service_rows),
            service_table,
            service_wait: Cell::default(),
            busy: Cell::default(),
            starts: RefCell::default(),
            start_rows: RefCell::new(start_rows),
            start_table,
            entries: std::sync::Arc::new(apps::entries()),
            performance,
            message: RefCell::default(),
        });
        this.connect();
        this.shell.select("Processes");
        this.shell.window.present();
        this.app_table.focus();
        // Ends with the window.
        glib::spawn_future_local(updates::follow(Rc::downgrade(&this)));
        // The handlers below hold weak references only.
        let keep = RefCell::new(Some(this.clone()));
        this.shell
            .window
            .connect_destroy(move |_| drop(keep.take()));
    }

    fn connect(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.shell.connect_page({
            let weak = weak.clone();
            move |name| {
                if let Some(this) = weak.upgrade() {
                    this.show_page(name);
                }
            }
        });
        self.search.connect_search_changed({
            let weak = weak.clone();
            move |search| {
                if let Some(this) = weak.upgrade() {
                    for table in this.tables() {
                        table.set_filter(&search.text());
                    }
                }
            }
        });
        for table in self.tables() {
            let weak = weak.clone();
            table.connect_selected(move || {
                if let Some(this) = weak.upgrade() {
                    this.message.take();
                    this.show_selection();
                }
            });
        }
        self.end.connect_clicked({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.act_on_selected();
                }
            }
        });
        self.restart.connect_clicked({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.change_service(Action::Restart);
                }
            }
        });
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed({
            move |_, key, _, modifiers| {
                let Some(this) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                let control = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
                let typing = !this.search.text().is_empty();
                match key {
                    gdk::Key::Escape if this.prompt.is_open() => {
                        this.prompt.close();
                        this.focus_table();
                    }
                    gdk::Key::f if control => {
                        this.search.grab_focus();
                    }
                    gdk::Key::Escape if typing => {
                        this.search.set_text("");
                        this.focus_table();
                    }
                    gdk::Key::Escape => this.shell.window.close(),
                    // Enter and the arrows lead from the filter to the list.
                    gdk::Key::Down | gdk::Key::Return if this.search_has_focus() => {
                        this.focus_table();
                    }
                    gdk::Key::Delete if this.ends_tasks() && !this.search_has_focus() => {
                        this.end_selected();
                    }
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            }
        });
        self.shell.window.add_controller(keys);
    }

    fn search_has_focus(&self) -> bool {
        let focus = gtk::prelude::GtkWindowExt::focus(&self.shell.window);
        focus.is_some_and(|widget| widget.is_ancestor(&self.search))
    }

    fn tables(&self) -> [&Table<Data>; 4] {
        [
            &self.app_table,
            &self.process_table,
            &self.service_table,
            &self.start_table,
        ]
    }

    /// Delete on Services would stop one by accident.
    fn ends_tasks(&self) -> bool {
        self.shell.shows("Processes") || self.shell.shows("Details")
    }

    fn table(&self) -> Option<&Table<Data>> {
        let names = ["Processes", "Details", "Services", "Startup apps"];
        let shown = names.into_iter().zip(self.tables());
        shown
            .filter(|(name, _)| self.shell.shows(name))
            .map(|(_, table)| table)
            .next()
    }

    fn focus_table(&self) {
        if let Some(table) = self.table() {
            table.focus();
        }
    }

    fn show_page(self: &Rc<Self>, name: &str) {
        let table = self.table().is_some();
        self.search.set_visible(table);
        self.search.set_placeholder_text(Some(match name {
            "Details" => "Filter by name, PID or command",
            "Services" => "Filter by name, PID or description",
            "Startup apps" => "Filter by name or command",
            _ => "Filter by name or PID",
        }));
        self.end.set_visible(table && name != "Startup apps");
        self.restart.set_visible(name == "Services");
        self.prompt.close();
        self.message.take();
        self.service_wait.set(0);
        if name == "Startup apps" {
            let config = sway::config();
            self.starts
                .replace(config.map_or_else(Vec::new, |config| startup::list(&config)));
            self.show_starts();
        }
        self.follow_services();
        self.show_processes();
        if let Some(table) = self.table() {
            table.refresh();
        }
        self.show_selection();
        self.show_status();
    }

    fn selected(&self) -> Option<Row> {
        self.table()?.selected()
    }

    fn show_selection(&self) {
        if self.shell.shows("Services") {
            return self.show_service();
        }
        let row = self.selected();
        let protected = row
            .as_ref()
            .and_then(|row| row.data::<Data>().protected.clone());
        let force = row.as_ref().is_some_and(rows::resists);
        self.end.set_sensitive(row.is_some() && protected.is_none());
        self.end
            .set_label(if force { "Force kill" } else { "End task" });
        self.end
            .set_tooltip_text(protected.as_deref().or(match force {
                true => Some("It did not end when asked. Unsaved work is lost."),
                false => None,
            }));
    }

    fn act_on_selected(self: &Rc<Self>) {
        if !self.shell.shows("Services") {
            return self.end_selected();
        }
        if let Some(row) = self.service_table.selected() {
            let up = systemd::is_up(row.data::<Data>().state);
            self.change_service(if up { Action::Stop } else { Action::Start });
        }
    }

    fn say(&self, message: String) {
        self.message.replace(Some(message));
        self.show_status();
    }

    /// Asks it to end; when that did not help, ends it for it.
    fn end_selected(&self) {
        let Some(row) = self.selected() else {
            return;
        };
        let data = row.data::<Data>().clone();
        if data.protected.is_some() {
            return;
        }
        let (targets, signal) = match rows::resists(&row) {
            true => (&data.members, Signal::KILL),
            false => (&data.roots, Signal::TERM),
        };
        let error = targets.iter().find_map(|&id| end::send(id, signal).err());
        self.message
            .replace(error.map(|error| format!("Cannot end {}: {error}", data.name)));
        row.mark();
        self.show_selection();
        self.show_status();
    }
}
