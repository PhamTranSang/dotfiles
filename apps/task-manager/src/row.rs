//! One line of a table: an app, a process, a service or a startup command.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use gtk::prelude::{Cast, ListModelExtManual, ObjectExt};
use gtk::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use crate::apps::{self, App};
use crate::sample::{Id, Process};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Section {
    App,
    #[default]
    Background,
    /// Services of systemd.
    Session,
    System,
    /// Commands in the config of sway.
    Startup,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::App => "Apps",
            Section::Background => "Background processes",
            Section::Session => "Your session",
            Section::System => "System",
            Section::Startup => "Sway",
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Data {
    pub name: String,
    pub icon: Option<String>,
    pub section: Section,
    pub cpu: f64,
    pub memory: u64,
    pub disk: Option<f64>,
    pub gpu: Option<f64>,
    pub threads: u32,
    /// Only for a process and a service that runs.
    pub pid: Option<i32>,
    pub user: String,
    pub state: &'static str,
    /// For a service its description.
    pub command: String,
    /// When a service or a startup command starts.
    pub starts: &'static str,
    /// Where a startup command stands.
    pub source: String,
    /// What gets the polite signal, and what the hard one.
    pub roots: Vec<Id>,
    pub members: Vec<Id>,
    /// Why it cannot be ended, or a service not be started.
    pub protected: Option<String>,
}

mod imp {
    use std::cell::{Cell, RefCell};

    use gtk::glib;
    use gtk::subclass::prelude::{ObjectImpl, ObjectSubclass};

    use super::Data;
    use crate::sample::Id;

    #[derive(Default)]
    pub struct Row {
        pub data: RefCell<Data>,
        pub children: RefCell<Option<super::List<Id>>>,
        /// It got the polite signal at this time of the monotonic clock.
        pub asked: Cell<Option<i64>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Row {
        const NAME: &'static str = "TaskManagerRow";
        type Type = super::Row;
    }

    impl ObjectImpl for Row {
        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: std::sync::OnceLock<Vec<glib::subclass::Signal>> =
                std::sync::OnceLock::new();
            SIGNALS.get_or_init(|| vec![glib::subclass::Signal::builder("changed").build()])
        }
    }
}

glib::wrapper! {
    pub struct Row(ObjectSubclass<imp::Row>);
}

impl Row {
    fn new(data: Data) -> Self {
        let row: Row = glib::Object::new();
        // The tree asks for them as soon as it gets the row.
        if data.pid.is_none() {
            row.imp().children.replace(Some(List::new()));
        }
        row.imp().data.replace(data);
        row
    }

    pub fn data(&self) -> std::cell::Ref<'_, Data> {
        self.imp().data.borrow()
    }

    fn update(&self, data: Data) {
        // Most processes sleep; their cells stay as they are.
        if *self.data() == data {
            return;
        }
        self.imp().data.replace(data);
        self.emit_by_name::<()>("changed", &[]);
    }

    pub fn connect_changed(&self, run: impl Fn(&Row) + 'static) -> glib::SignalHandlerId {
        self.connect_local("changed", false, move |values| {
            if let Some(Ok(row)) = values.first().map(|value| value.get::<Row>()) {
                run(&row);
            }
            None
        })
    }

    /// Apps and startup commands; a service has no icon.
    pub fn has_icon(&self) -> bool {
        let data = self.data();
        match data.section {
            Section::App | Section::Background => data.pid.is_none(),
            Section::Startup => true,
            Section::Session | Section::System => false,
        }
    }

    /// The processes of an app.
    pub fn children(&self) -> Option<gio::ListStore> {
        let children = self.imp().children.borrow();
        children.as_ref().map(|children| children.store.clone())
    }

    pub fn set_asked(&self) {
        self.imp().asked.set(Some(glib::monotonic_time()));
    }

    /// It had three seconds to end and is still here.
    pub fn resists(&self) -> bool {
        let asked = self.imp().asked.get();
        asked.is_some_and(|at| glib::monotonic_time() - at > 3_000_000)
    }

    /// `text` must be in lower case. A process also matches by its command.
    pub fn matches(&self, text: &str, commands: bool) -> bool {
        let data = self.data();
        let own = data.name.to_lowercase().contains(text)
            || commands && data.command.to_lowercase().contains(text)
            || data.pid.is_some_and(|pid| pid.to_string() == text);
        own || self.children().is_some_and(|children| {
            children
                .iter::<Row>()
                .flatten()
                .any(|child| child.matches(text, commands))
        })
    }
}

/// Keeps the same row for the same thing, so that the selection and the
/// scrolling stay.
pub struct List<K> {
    pub store: gio::ListStore,
    rows: HashMap<K, Row>,
}

impl<K: Eq + Hash + Clone> List<K> {
    pub fn new() -> Self {
        List {
            store: gio::ListStore::new::<Row>(),
            rows: HashMap::new(),
        }
    }

    pub fn update(&mut self, items: Vec<(K, Data)>) {
        let keys: HashSet<K> = items.iter().map(|(key, _)| key.clone()).collect();
        let gone: HashSet<Row> = self
            .rows
            .extract_if(|key, _| !keys.contains(key))
            .map(|(_, row)| row)
            .collect();
        if !gone.is_empty() {
            self.store.retain(|row| {
                let row = row.downcast_ref::<Row>();
                row.is_none_or(|row| !gone.contains(row))
            });
        }
        let mut new = Vec::new();
        for (key, data) in items {
            match self.rows.get(&key) {
                Some(row) => row.update(data),
                None => {
                    let row = Row::new(data);
                    new.push(row.clone());
                    self.rows.insert(key, row);
                }
            }
        }
        self.store.extend_from_slice(&new);
    }
}

pub fn update_processes<'a>(list: &mut List<Id>, processes: impl Iterator<Item = &'a Process>) {
    list.update(
        processes
            .map(|process| (process.id, of_process(process)))
            .collect(),
    );
}

pub fn update_apps(list: &mut List<String>, apps: &[App], processes: &[Process]) {
    let of = |app: &App| -> Vec<&Process> {
        let members = app.members.iter();
        members.map(|&index| &processes[index]).collect()
    };
    list.update(
        apps.iter()
            .map(|app| (app.key.clone(), of_app(app, &of(app))))
            .collect(),
    );
    for app in apps {
        let Some(row) = list.rows.get(&app.key) else {
            continue;
        };
        let section = row.data().section;
        // The kernel has hundreds, and nobody can end them.
        let members = match app.roots.is_empty() {
            true => Vec::new(),
            false => of(app),
        };
        let mut children = row.imp().children.borrow_mut();
        let Some(children) = children.as_mut() else {
            continue;
        };
        children.update(
            members
                .into_iter()
                .map(|process| {
                    let data = Data {
                        section,
                        ..of_process(process)
                    };
                    (process.id, data)
                })
                .collect(),
        );
    }
}

fn of_process(process: &Process) -> Data {
    Data {
        name: process.name.clone(),
        cpu: process.cpu,
        memory: process.memory,
        disk: process.disk,
        gpu: process.gpu,
        threads: process.threads,
        pid: Some(process.id.pid),
        user: process.user.clone(),
        state: match process.state {
            'R' => "Running",
            'D' => "Waiting for disk",
            'T' | 't' => "Stopped",
            'Z' => "Ended",
            'I' => "Idle",
            _ => "Sleeping",
        },
        command: match process.command.is_empty() {
            true => format!("[{}]", process.name),
            false => process.command.clone(),
        },
        roots: vec![process.id],
        members: vec![process.id],
        protected: protection(process),
        ..Data::default()
    }
}

fn of_app(app: &App, members: &[&Process]) -> Data {
    let root = members
        .iter()
        .find(|process| app.roots.contains(&process.id));
    Data {
        name: app.name.clone(),
        icon: app.icon.clone(),
        section: match app.has_window {
            true => Section::App,
            false => Section::Background,
        },
        cpu: members.iter().map(|process| process.cpu).sum(),
        memory: members.iter().map(|process| process.memory).sum(),
        disk: members
            .iter()
            .filter_map(|process| process.disk)
            .reduce(|sum, next| sum + next),
        gpu: members
            .iter()
            .filter_map(|process| process.gpu)
            .reduce(|sum, next| sum + next)
            .map(|sum| sum.min(100.0)),
        threads: members.iter().map(|process| process.threads).sum(),
        command: root.map_or_else(String::new, |process| process.command.clone()),
        roots: app.roots.clone(),
        members: members.iter().map(|process| process.id).collect(),
        protected: match members.first() {
            Some(process) if app.roots.is_empty() => protection(process),
            _ => members
                .iter()
                .filter(|process| app.roots.contains(&process.id))
                .find_map(|process| protection(process)),
        },
        ..Data::default()
    }
}

fn protection(process: &Process) -> Option<String> {
    if process.kernel {
        Some("Part of the Linux kernel".into())
    } else if process.uid != rustix::process::getuid().as_raw() {
        Some(format!("Belongs to {}", process.user))
    } else if apps::holds_session(&process.name) {
        Some("Holds your session; log out instead".into())
    } else {
        None
    }
}
