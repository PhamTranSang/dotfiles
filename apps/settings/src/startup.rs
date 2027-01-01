//! Startup apps page: what sway starts at login, from the "exec" lines in the
//! settings. Those in `sway/config` belong to the desktop itself.

use std::rc::Rc;

use gtk::prelude::{
    AccessibleExtManual, AppInfoExt, BoxExt, Cast, EditableExt, ListBoxRowExt, ObjectExt,
    PopoverExt, WidgetExt,
};
use gtk::{gio, glib};
use kit::ui;

use crate::{Notice, store};

const EXEC: &str = "exec --no-startup-id ";
/// Before the line of an app that is switched off.
const OFF: &str = "#off ";

pub struct Startup {
    pub root: gtk::Box,
    list: gtk::Box,
    add: gtk::MenuButton,
    notice: Notice,
}

impl Startup {
    pub fn new(notice: &Notice) -> Rc<Self> {
        let root = ui::vbox(8);
        let list = ui::card(&[]);
        let add = gtk::MenuButton::builder()
            .label("Add an app")
            .halign(gtk::Align::Start)
            .css_classes(["add"])
            .build();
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
            add,
            notice: notice.clone(),
        });
        // Made when it opens: that reads the files of all apps.
        let weak = Rc::downgrade(&this);
        this.add.set_create_popup_func(move |button| {
            if let Some(this) = weak.upgrade() {
                button.set_popover(Some(&this.choice()));
            }
        });
        this
    }

    pub fn reload(self: &Rc<Self>) {
        ui::clear(&self.list);
        let apps = gio::AppInfo::all();
        let text = store::read();
        let lines = text.lines().filter_map(|line| Some((line, parse(line)?)));
        for (line, (on, command)) in lines {
            self.list.append(&self.row(line, on, command, &apps));
        }
        if self.list.first_child().is_none() {
            self.list.append(&ui::label("No apps", &["dim"]));
        }
    }

    fn row(
        self: &Rc<Self>,
        line: &str,
        on: bool,
        command: &str,
        apps: &[gio::AppInfo],
    ) -> gtk::Box {
        let program = program(command);
        let app = apps
            .iter()
            .filter(|app| program_of(app).as_deref() == Some(program))
            .max_by_key(|app| app.should_show());
        let name = app.map_or_else(|| program.to_owned(), |app| app.name().into());
        let icon = gtk::Image::builder().pixel_size(24).build();
        match app.and_then(|app| app.icon()) {
            Some(shown) => icon.set_from_gicon(&shown),
            None => icon.set_icon_name(Some("application-x-executable")),
        }
        let switch = gtk::Switch::builder()
            .active(on)
            .valign(gtk::Align::Center)
            .build();
        switch.update_property(&[gtk::accessible::Property::Label(&name)]);
        switch.connect_active_notify({
            let this = Rc::downgrade(self);
            let (line, command) = (line.to_owned(), command.to_owned());
            move |switch| {
                if let Some(this) = this.upgrade() {
                    this.replace(&line, Some(&write(switch.is_active(), &command)));
                }
            }
        });
        let remove = ui::action("Remove", {
            let (this, line) = (Rc::downgrade(self), line.to_owned());
            move || {
                if let Some(this) = this.upgrade() {
                    this.replace(&line, None);
                }
            }
        });
        let controls = ui::hbox(10, &[remove.upcast_ref(), switch.upcast_ref()]);
        let words = ui::setting(&name, command, &controls);
        words.set_hexpand(true);
        ui::hbox(12, &[icon.upcast_ref(), words.upcast_ref()])
    }

    fn replace(self: &Rc<Self>, old: &str, new: Option<&str>) {
        let text = replaced(&store::read(), old, new);
        self.notice.report(store::write(&text));
        // Not from within the signal of a widget that goes away.
        let this = self.clone();
        glib::idle_add_local_once(move || this.reload());
    }

    /// All apps of the menu, with a filter.
    fn choice(self: &Rc<Self>) -> gtk::Popover {
        let mut apps: Vec<gio::AppInfo> = gio::AppInfo::all()
            .into_iter()
            .filter(|app| app.should_show())
            .collect();
        apps.sort_by_key(|app| app.name().to_lowercase());
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["app-list"])
            .build();
        for app in &apps {
            let icon = gtk::Image::builder().pixel_size(20).build();
            if let Some(shown) = app.icon() {
                icon.set_from_gicon(&shown);
            }
            let name = ui::wide_label(&app.name(), &[]);
            list.append(&ui::hbox(10, &[icon.upcast_ref(), name.upcast_ref()]));
        }
        let search = gtk::SearchEntry::builder()
            .placeholder_text("Filter")
            .build();
        let names: Vec<String> = apps.iter().map(|app| app.name().to_lowercase()).collect();
        list.set_filter_func({
            let search = search.clone();
            move |row| {
                let name = names.get(row.index() as usize);
                name.is_some_and(|name| name.contains(&search.text().trim().to_lowercase()))
            }
        });
        search.connect_search_changed({
            let list = list.clone();
            move |_| list.invalidate_filter()
        });
        // Enter takes the first app that is left.
        search.connect_activate({
            let list = list.downgrade();
            move |_| {
                let rows = list.upgrade().into_iter();
                let mut rows =
                    rows.flat_map(|list| (0..).map_while(move |at| list.row_at_index(at)));
                if let Some(row) = rows.find(|row| row.is_child_visible()) {
                    row.activate();
                }
            }
        });
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_width(280)
            .min_content_height(300)
            .child(&list)
            .build();
        let content = ui::vbox(6);
        content.append(&search);
        content.append(&scroll);
        let popover = gtk::Popover::builder().child(&content).build();
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        list.connect_row_activated({
            let (this, popover) = (Rc::downgrade(self), popover.downgrade());
            move |_, row| {
                if let Some(popover) = popover.upgrade() {
                    popover.popdown();
                }
                if let (Some(this), Some(app)) = (this.upgrade(), apps.get(row.index() as usize)) {
                    this.start(app);
                }
            }
        });
        popover
    }

    fn start(self: &Rc<Self>, app: &gio::AppInfo) {
        let line = command(app).map(|command| write(true, &command));
        let text = store::read();
        match line {
            Some(line) if !text.lines().any(|old| old == line) => {
                let text = format!("{}\n{line}\n", text.trim_end());
                self.notice.report(store::write(&text));
                self.reload();
            }
            Some(_) => self.notice.show("This app is in the list already"),
            None => self.notice.show("This app does not say how to start it"),
        }
    }
}

/// Whether it is switched on, and its command.
fn parse(line: &str) -> Option<(bool, &str)> {
    match line.strip_prefix(OFF) {
        Some(rest) => Some((false, rest.strip_prefix(EXEC)?)),
        None => Some((true, line.strip_prefix(EXEC)?)),
    }
}

fn write(on: bool, command: &str) -> String {
    format!("{}{EXEC}{command}", if on { "" } else { OFF })
}

fn replaced(text: &str, old: &str, new: Option<&str>) -> String {
    let lines = text.lines();
    let lines = lines.filter_map(|line| if line == old { new } else { Some(line) });
    lines.map(|line| format!("{line}\n")).collect()
}

/// Skips "env" and its variables.
fn program(command: &str) -> &str {
    let mut words = command.split_whitespace();
    let word = words.find(|word| *word != "env" && !word.contains('='));
    let word = word.unwrap_or(command).trim_matches('"');
    word.rsplit('/').next().unwrap_or(word)
}

fn program_of(app: &gio::AppInfo) -> Option<String> {
    let command = app.commandline()?;
    Some(program(command.to_str()?).to_owned())
}

fn command(app: &gio::AppInfo) -> Option<String> {
    let id = app.id()?;
    let line = app.commandline()?.to_str()?.to_owned();
    Some(
        simple(&line).unwrap_or_else(|| format!("gtk4-launch {}", id.trim_end_matches(".desktop"))),
    )
}

/// Without the places for files. `None` when sway would read it otherwise.
fn simple(line: &str) -> Option<String> {
    if line.contains([';', ',', '$', '\'', '"', '`', '\\', '~']) {
        return None;
    }
    let words = line.split_whitespace();
    let words: Vec<&str> = words.filter(|word| !word.starts_with('%')).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::{parse, program, replaced, simple, write};

    #[test]
    fn switches_a_line() {
        let on = "exec --no-startup-id env A=1 flameshot";
        let off = "#off exec --no-startup-id env A=1 flameshot";
        assert_eq!(parse(on), Some((true, "env A=1 flameshot")));
        assert_eq!(parse(off), Some((false, "env A=1 flameshot")));
        assert_eq!(parse("# exec nothing"), None);
        assert_eq!(write(false, "env A=1 flameshot"), off);
        let text = format!("# a\n{on}\nset $b 1\n");
        assert_eq!(
            replaced(&text, on, Some(off)),
            format!("# a\n{off}\nset $b 1\n")
        );
        assert_eq!(replaced(&text, on, None), "# a\nset $b 1\n");
    }

    #[test]
    fn makes_a_command() {
        assert_eq!(program("env A=1 /usr/bin/flameshot -x"), "flameshot");
        assert_eq!(simple("firefox %u").as_deref(), Some("firefox"));
        assert_eq!(simple("sh -c \"a; b\""), None);
    }
}
