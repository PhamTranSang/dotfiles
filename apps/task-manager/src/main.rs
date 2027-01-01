//! Task manager with the layout of the one in Windows and the look of Maia.
//!
//! `task-manager` opens the window; a second start brings it back, or closes
//! it when it already has the keyboard.

mod apps;
mod chart;
mod end;
mod format;
mod gpu;
mod password;
mod performance;
mod row;
mod sample;
mod services;
mod startup;
mod table;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::{
    AppInfoExt, ApplicationExt, ApplicationExtManual, BoxExt, ButtonExt, Cast, EditableExt,
    EventControllerExt, GtkApplicationExt, GtkWindowExt, IconExt, ListModelExt, ListModelExtManual,
    WidgetExt,
};
use gtk::{gdk, gio, glib};
use rustix::process::Signal;

use kit::shell::{Page, Shell};
use kit::{sway, ui};

use apps::Entry;
use password::Prompt;
use performance::Performance;
use row::{List, Row, Section};
use sample::{Id, Sampler};
use services::{Action, Outcome, Services};
use startup::Start;
use table::Table;

const ID: &str = "local.dotfiles.TaskManager";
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

/// A thin bar with a name and a value, like the drives in Maia.
struct Meter {
    bar: gtk::ProgressBar,
    value: gtk::Label,
}

struct Window {
    shell: Rc<Shell>,
    search: gtk::SearchEntry,
    restart: gtk::Button,
    end: gtk::Button,
    prompt: Rc<Prompt>,
    status: gtk::Label,
    uptime: gtk::Label,
    meters: [Meter; 3],
    app_rows: RefCell<List<String>>,
    process_rows: RefCell<List<Id>>,
    app_table: Table,
    process_table: Table,
    /// Of the last second, with the threads of the kernel.
    processes: RefCell<Vec<sample::Process>>,
    apps: RefCell<Vec<apps::App>>,
    services: std::sync::Arc<std::sync::Mutex<Services>>,
    service_rows: RefCell<List<services::Key>>,
    service_table: Table,
    /// The seconds until the list of services is read again.
    service_wait: Cell<u32>,
    /// A service is being started or stopped.
    busy: Cell<bool>,
    starts: RefCell<Vec<Start>>,
    start_rows: RefCell<List<String>>,
    start_table: Table,
    entries: std::sync::Arc<Vec<Entry>>,
    performance: Performance,
    /// News of the last action, above all what it could not do.
    message: RefCell<Option<String>>,
    pressed: Rc<Cell<bool>>,
}

fn main() -> glib::ExitCode {
    kit::memory::draw_light();
    let app = gtk::Application::builder().application_id(ID).build();
    app.connect_startup(|_| {
        kit::theme::load(include_str!("style.css"));
        kit::memory::give_back();
    });
    app.connect_activate(|app| match app.active_window() {
        Some(window) if window.is_active() => window.close(),
        Some(window) => {
            window.present();
            sway::focus(ID);
        }
        None => Window::open(app),
    });
    app.run()
}

/// The installed apps; those of the menu first.
fn entries() -> Vec<Entry> {
    let mut apps = gio::AppInfo::all();
    apps.sort_by_key(|app| !app.should_show());
    apps.iter()
        .map(|app| {
            let id = app.id().unwrap_or_default();
            let program = app.executable();
            let program = program.as_deref().and_then(std::path::Path::file_name);
            Entry {
                id: id.trim_end_matches(".desktop").to_owned(),
                name: app.name().into(),
                program: program
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                icon: app
                    .icon()
                    .and_then(|icon| IconExt::to_string(&icon))
                    .map(Into::into),
            }
        })
        .collect()
}

fn meter(name: &str) -> (gtk::Box, Meter) {
    let value = ui::wide_label("", &["dim"]);
    value.set_xalign(1.0);
    let line = ui::hbox(8, &[ui::label(name, &[]).upcast_ref(), value.upcast_ref()]);
    let bar = gtk::ProgressBar::new();
    bar.add_css_class(&name.to_lowercase());
    let whole = ui::vbox(5);
    whole.add_css_class("meter");
    whole.append(&line);
    whole.append(&bar);
    (whole, Meter { bar, value })
}

impl Window {
    fn open(app: &gtk::Application) {
        let app_rows = List::new();
        let process_rows = List::new();
        let app_table = Table::apps(&app_rows.store);
        let process_table = Table::details(&process_rows.store);
        let service_rows = List::new();
        let service_table = Table::services(&service_rows.store);
        let start_rows = List::new();
        let start_table = Table::startup(&start_rows.store);
        let performance = Performance::new();
        let shell = Shell::new(app, "Task Manager", (1100, 700), &PAGES);
        shell.add("Processes", &app_table.page);
        shell.add("Performance", &performance.page);
        shell.add("Details", &process_table.page);
        shell.add("Services", &service_table.page);
        shell.add("Startup apps", &start_table.page);
        let usage = ui::label("Usage", &["section"]);
        shell.side.append(&usage);
        let meters = ["CPU", "Memory", "Disk"].map(|name| {
            let (whole, meter) = meter(name);
            shell.side.append(&whole);
            meter
        });

        let search = gtk::SearchEntry::builder()
            .placeholder_text("Filter")
            .width_request(270)
            .build();
        let restart = gtk::Button::builder()
            .label("Restart")
            .css_classes(["action"])
            .build();
        let end = gtk::Button::builder()
            .label("End task")
            .css_classes(["primary"])
            .build();
        let prompt = Prompt::new();
        shell.tools.append(&search);
        shell.tools.append(&restart);
        shell.tools.append(&end);
        shell.add_below_title(&prompt.bar);
        let status = ui::wide_label("", &["dim"]);
        let uptime = ui::label("", &["dim"]);
        let foot = ui::hbox(12, &[status.upcast_ref(), uptime.upcast_ref()]);
        foot.add_css_class("foot");
        shell.content.append(&foot);
        // Typing anywhere filters.
        search.set_key_capture_widget(Some(&shell.window));
        let this = Rc::new(Window {
            pressed: table::watch_press(&shell.window),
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
            entries: std::sync::Arc::new(entries()),
            performance,
            message: RefCell::default(),
        });
        this.connect();
        this.shell.select("Processes");
        this.shell.window.present();
        this.app_table.focus();
        // Ends with the window.
        glib::spawn_future_local(follow(Rc::downgrade(&this)));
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

    fn tables(&self) -> [&Table; 4] {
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

    fn table(&self) -> Option<&Table> {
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

    /// Brings the open table up to date; the others wait until they are shown.
    fn show_processes(&self) {
        let processes = self.processes.borrow();
        if self.shell.shows("Processes") {
            row::update_apps(
                &mut self.app_rows.borrow_mut(),
                &self.apps.borrow(),
                &processes,
            );
        } else if self.shell.shows("Details") {
            // The app list sums up the many threads of the kernel in one row.
            let programs = processes.iter().filter(|process| !process.kernel);
            row::update_processes(&mut self.process_rows.borrow_mut(), programs);
        }
    }

    fn show_starts(&self) {
        let (starts, processes) = (self.starts.borrow(), self.processes.borrow());
        let rows = starts.iter().map(|start| {
            let data = startup::row(start, &processes, &self.entries);
            (format!("{} {}", start.source, start.command), data)
        });
        self.start_rows.borrow_mut().update(rows.collect());
    }

    fn selected(&self) -> Option<Row> {
        self.table()?.selected()
    }

    fn show_selection(&self) {
        if self.shell.shows("Services") {
            return self.show_service();
        }
        let row = self.selected();
        let protected = row.as_ref().and_then(|row| row.data().protected.clone());
        let force = row.as_ref().is_some_and(Row::resists);
        self.end.set_sensitive(row.is_some() && protected.is_none());
        self.end
            .set_label(if force { "Force kill" } else { "End task" });
        self.end
            .set_tooltip_text(protected.as_deref().or(match force {
                true => Some("It did not end when asked. Unsaved work is lost."),
                false => None,
            }));
    }

    fn show_service(&self) {
        let row = self.service_table.selected();
        let data = row.as_ref().map(|row| row.data());
        let up = data.as_ref().is_none_or(|data| services::is_up(data.state));
        let protected = data.as_ref().and_then(|data| data.protected.as_deref());
        let free = data.is_some() && protected.is_none() && !self.busy.get();
        self.end.set_label(if up { "Stop" } else { "Start" });
        self.end.set_sensitive(free);
        self.end.set_tooltip_text(protected);
        self.restart.set_sensitive(free && up);
        self.restart.set_tooltip_text(protected);
    }

    fn act_on_selected(self: &Rc<Self>) {
        if !self.shell.shows("Services") {
            return self.end_selected();
        }
        if let Some(row) = self.service_table.selected() {
            let up = services::is_up(row.data().state);
            self.change_service(if up { Action::Stop } else { Action::Start });
        }
    }

    fn change_service(self: &Rc<Self>, action: Action) {
        if let Some(row) = self.service_table.selected() {
            let data = row.data();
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
                move || services::run(section, &name, action, password.as_deref())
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

    fn say(&self, message: String) {
        self.message.replace(Some(message));
        self.show_status();
    }

    /// Called every second. Reads the services every third one, while shown.
    fn follow_services(self: &Rc<Self>) {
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

    /// Asks it to end; when that did not help, ends it for it.
    fn end_selected(&self) {
        let Some(row) = self.selected() else {
            return;
        };
        let data = row.data().clone();
        if data.protected.is_some() {
            return;
        }
        let (targets, signal) = match row.resists() {
            true => (&data.members, Signal::KILL),
            false => (&data.roots, Signal::TERM),
        };
        let error = targets.iter().find_map(|&id| end::send(id, signal).err());
        self.message
            .replace(error.map(|error| format!("Cannot end {}: {error}", data.name)));
        row.set_asked();
        self.show_selection();
        self.show_status();
    }

    fn show_status(&self) {
        if let Some(message) = &*self.message.borrow() {
            self.status.set_label(message);
            return;
        }
        if self.shell.shows("Services") {
            let rows = self.service_rows.borrow();
            let count = |state: &str| {
                let rows = rows.store.iter::<Row>().flatten();
                rows.filter(|row| row.data().state == state).count()
            };
            self.status.set_label(&format!(
                "{} services \u{b7} {} running, {} failed",
                rows.store.n_items(),
                count("Running"),
                count("Failed")
            ));
            return;
        }
        if self.shell.shows("Startup apps") {
            self.status
                .set_label("What Sway starts at login. Turn apps on and off in Settings.");
            return;
        }
        let list = self.apps.borrow();
        let apps = list.iter().filter(|app| app.has_window).count();
        let others = list.len() - apps;
        let processes = self.processes.borrow();
        let processes = processes.iter().filter(|process| !process.kernel).count();
        let app = if apps == 1 { "app" } else { "apps" };
        self.status.set_label(&format!(
            "{apps} {app}, {others} in the background \u{b7} {processes} processes"
        ));
    }

    fn update(self: &Rc<Self>, sample: Sample) {
        let Sample {
            machine,
            processes,
            apps,
        } = sample;
        let memory = machine.memory;
        let used = memory.total.saturating_sub(memory.available) as f64;
        let share = used / memory.total.max(1) as f64;
        let values = [
            (machine.cpu / 100.0, format!("{:.0}%", machine.cpu)),
            (share, format!("{} used", format::bytes(used))),
            (
                machine.disk_busy / 100.0,
                format::rate(machine.disk.input + machine.disk.output),
            ),
        ];
        for (meter, (part, text)) in self.meters.iter().zip(values) {
            meter.bar.set_fraction(part.clamp(0.0, 1.0));
            meter.value.set_label(&text);
        }
        self.uptime
            .set_label(&format!("Up {}", format::duration(machine.uptime)));
        self.performance.update(&machine, &processes);
        self.processes.replace(processes);
        self.apps.replace(apps);
        self.show_processes();
        if self.shell.shows("Startup apps") {
            self.show_starts();
        }
        self.follow_services();
        if let Some(table) = self.table() {
            table.refresh();
        }
        self.show_selection();
        self.show_status();
    }
}

struct Sample {
    machine: sample::Machine,
    processes: Vec<sample::Process>,
    apps: Vec<apps::App>,
}

/// Brings new numbers every second while the window is open.
async fn follow(window: std::rc::Weak<Window>) {
    let Some(entries) = window.upgrade().map(|window| window.entries.clone()) else {
        return;
    };
    let Ok(mut sampler) = gio::spawn_blocking(Sampler::new).await else {
        return;
    };
    // The first rates need a moment to compare with.
    let mut pause = Duration::from_millis(250);
    loop {
        glib::timeout_future(pause).await;
        pause = Duration::from_secs(1);
        let entries = entries.clone();
        let work = gio::spawn_blocking(move || {
            let (machine, processes) = sampler.sample();
            let windows: HashMap<i32, String> = sway::windows();
            let apps = apps::group(&processes, &windows, &entries);
            let sample = Sample {
                machine,
                processes,
                apps,
            };
            (sampler, sample)
        });
        let Ok((back, sample)) = work.await else {
            return;
        };
        sampler = back;
        let Some(window) = window.upgrade() else {
            return;
        };
        if !window.pressed.get() {
            window.update(sample);
        }
    }
}
