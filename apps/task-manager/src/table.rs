//! The tables of all pages but Performance.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

use gtk::prelude::{
    AdjustmentExt, BoxExt, Cast, CastNone, EventControllerExt, FilterExt, IconExt, IsA,
    ListModelExt, ObjectExt, SorterExt, WidgetExt,
};
use gtk::{gio, glib, pango};

use crate::format;
use crate::row::{Data, Row, Section};
use crate::services;

/// Shades for cells of busy rows.
const HEAT: [&str; 4] = ["heat1", "heat2", "heat3", "heat4"];

/// About the height of a section title. A list moved by less is at its top.
const TITLE: f64 = 40.0;

pub struct Table {
    pub page: gtk::ScrolledWindow,
    view: gtk::ColumnView,
    filter: gtk::CustomFilter,
    text: Rc<RefCell<String>>,
    sorters: Vec<gtk::CustomSorter>,
    sections: Option<gtk::CustomSorter>,
    selection: gtk::SingleSelection,
}

struct Column {
    title: &'static str,
    /// The last one takes the rest without a width.
    width: i32,
    number: bool,
    text: fn(&Data) -> String,
    /// From 0 to 4.
    heat: fn(&Data) -> usize,
    compare: fn(&Data, &Data) -> Ordering,
}

fn cold(_: &Data) -> usize {
    0
}

fn level(value: f64, steps: [f64; 4]) -> usize {
    steps.iter().take_while(|&&step| value >= step).count()
}

fn by_name(a: &Data, b: &Data) -> Ordering {
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
}

/// As exact as it is shown. Otherwise rows that look the same would change places
/// every second, and each move draws them again.
fn shown(percent: f64) -> i64 {
    (percent * 10.0).round() as i64
}

const CPU: Column = Column {
    title: "CPU",
    width: 84,
    number: true,
    text: |data| format::percent(data.cpu),
    heat: |data| level(data.cpu, [0.5, 3.0, 10.0, 30.0]),
    compare: |a, b| shown(a.cpu).cmp(&shown(b.cpu)),
};

const MEMORY: Column = Column {
    title: "Memory",
    width: 96,
    number: true,
    text: |data| format::bytes(data.memory as f64),
    heat: |data| {
        level(
            data.memory as f64 / 1048576.0,
            [100.0, 500.0, 1500.0, 4000.0],
        )
    },
    compare: |a, b| a.memory.cmp(&b.memory),
};

const DISK: Column = Column {
    title: "Disk",
    width: 96,
    number: true,
    text: |data| data.disk.map_or_else(|| "\u{2013}".into(), format::rate),
    heat: |data| {
        level(
            data.disk.unwrap_or(0.0) / 1048576.0,
            [0.1, 1.0, 10.0, 100.0],
        )
    },
    compare: |a, b| {
        let value = |data: &Data| data.disk.unwrap_or(-1.0);
        value(a).total_cmp(&value(b))
    },
};

const GPU: Column = Column {
    title: "GPU",
    width: 84,
    number: true,
    text: |data| data.gpu.map_or_else(|| "\u{2013}".into(), format::percent),
    heat: |data| level(data.gpu.unwrap_or(0.0), [0.5, 3.0, 10.0, 30.0]),
    compare: |a, b| {
        let value = |data: &Data| shown(data.gpu.unwrap_or(-1.0));
        value(a).cmp(&value(b))
    },
};

const DETAILS: [Column; 8] = [
    Column {
        title: "PID",
        width: 72,
        number: true,
        text: |data| data.pid.map_or_else(String::new, |pid| pid.to_string()),
        heat: cold,
        compare: |a, b| a.pid.cmp(&b.pid),
    },
    Column {
        title: "User",
        width: 74,
        number: false,
        text: |data| data.user.clone(),
        heat: cold,
        compare: |a, b| a.user.cmp(&b.user),
    },
    Column {
        title: "Status",
        width: 92,
        number: false,
        text: |data| data.state.into(),
        heat: cold,
        compare: |a, b| a.state.cmp(b.state),
    },
    CPU,
    MEMORY,
    DISK,
    Column {
        title: "Threads",
        width: 76,
        number: true,
        text: |data| data.threads.to_string(),
        heat: cold,
        compare: |a, b| a.threads.cmp(&b.threads),
    },
    Column {
        title: "Command",
        width: 0,
        number: false,
        text: |data| data.command.clone(),
        heat: cold,
        compare: |a, b| a.command.cmp(&b.command),
    },
];

const SERVICES: [Column; 5] = [
    Column {
        title: "Status",
        width: 92,
        number: false,
        text: |data| data.state.into(),
        heat: |data| if data.state == "Failed" { 4 } else { 0 },
        compare: |a, b| services::rank(a.state).cmp(&services::rank(b.state)),
    },
    Column {
        title: "Starts",
        width: 104,
        number: false,
        text: |data| data.starts.into(),
        heat: cold,
        compare: |a, b| a.starts.cmp(b.starts),
    },
    Column {
        title: "PID",
        ..DETAILS[0]
    },
    USED,
    Column {
        title: "Description",
        ..DETAILS[7]
    },
];

/// What does not run uses none.
const USED: Column = Column {
    text: |data| match data.memory {
        0 => "\u{2013}".into(),
        bytes => format::bytes(bytes as f64),
    },
    ..MEMORY
};

const STARTUP: [Column; 5] = [
    Column {
        title: "Status",
        width: 92,
        number: false,
        text: |data| data.state.into(),
        heat: cold,
        compare: |a, b| a.state.cmp(b.state),
    },
    USED,
    Column {
        title: "Starts at",
        width: 106,
        number: false,
        text: |data| data.starts.into(),
        heat: cold,
        compare: |a, b| a.starts.cmp(b.starts),
    },
    Column {
        title: "Set in",
        width: 160,
        number: false,
        text: |data| data.source.clone(),
        heat: cold,
        compare: |a, b| a.source.cmp(&b.source),
    },
    Column {
        title: "Command",
        ..DETAILS[7]
    },
];

/// What a table shows besides its columns.
struct Form {
    /// Rows open to show their processes.
    tree: bool,
    sections: bool,
    /// Of the name, 0 for the rest.
    width: i32,
    /// Sorted by this column at first.
    first: &'static str,
    order: gtk::SortType,
}

/// The row of an item, which the tree wraps.
fn row_of(item: &glib::Object) -> Option<Row> {
    match item.downcast_ref::<gtk::TreeListRow>() {
        Some(line) => line.item().and_downcast(),
        None => item.clone().downcast().ok(),
    }
}

impl Table {
    /// Apps with their processes below them.
    pub fn apps(store: &gio::ListStore) -> Self {
        let form = Form {
            tree: true,
            sections: true,
            width: 0,
            first: "CPU",
            order: gtk::SortType::Descending,
        };
        Self::new(store, form, [CPU, MEMORY, DISK, GPU].into())
    }

    pub fn details(store: &gio::ListStore) -> Self {
        let form = Form {
            tree: false,
            sections: false,
            width: 170,
            first: "CPU",
            order: gtk::SortType::Descending,
        };
        Self::new(store, form, DETAILS.into())
    }

    pub fn services(store: &gio::ListStore) -> Self {
        let form = Form {
            tree: false,
            sections: true,
            width: 250,
            first: "Status",
            order: gtk::SortType::Ascending,
        };
        Self::new(store, form, SERVICES.into())
    }

    pub fn startup(store: &gio::ListStore) -> Self {
        let form = Form {
            tree: false,
            sections: false,
            width: 190,
            first: "Status",
            order: gtk::SortType::Descending,
        };
        Self::new(store, form, STARTUP.into())
    }

    fn new(store: &gio::ListStore, form: Form, columns: Vec<Column>) -> Self {
        let tree = form.tree;
        let text = Rc::new(RefCell::new(String::new()));
        let filter = gtk::CustomFilter::new({
            let text = text.clone();
            move |row| {
                let text = text.borrow();
                let row = row.downcast_ref::<Row>();
                text.is_empty() || row.is_some_and(|row| row.matches(&text, !tree))
            }
        });
        let found = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
        let view = gtk::ColumnView::builder()
            .show_column_separators(false)
            .show_row_separators(false)
            .build();
        let mut sorters = Vec::new();
        let mut add = |column: gtk::ColumnViewColumn, compare: fn(&Data, &Data) -> Ordering| {
            let sorter = gtk::CustomSorter::new(move |a, b| {
                let (Some(a), Some(b)) = (a.downcast_ref::<Row>(), b.downcast_ref::<Row>()) else {
                    return gtk::Ordering::Equal;
                };
                let (a, b) = (a.data(), b.data());
                compare(&a, &b).into()
            });
            column.set_sorter(Some(&sorter));
            column.set_resizable(true);
            view.append_column(&column);
            sorters.push(sorter);
        };
        add(name_column(&form), by_name);
        let mut first = None;
        // The name comes first.
        let numbers: Vec<bool> = std::iter::once(false)
            .chain(columns.iter().map(|column| column.number))
            .collect();
        for column in columns {
            let shown = value_column(&column);
            if column.title == form.first {
                first = Some(shown.clone());
            }
            add(shown, column.compare);
        }

        let sorted = if tree {
            let lines = gtk::TreeListModel::new(found, false, false, |row| {
                let children = row.downcast_ref::<Row>()?.children()?;
                Some(children.upcast())
            });
            let sorter = gtk::TreeListRowSorter::new(view.sorter());
            gtk::SortListModel::new(Some(lines), Some(sorter))
        } else {
            gtk::SortListModel::new(Some(found), view.sorter())
        };
        let sections = form.sections.then(|| {
            let sections = gtk::CustomSorter::new(|a, b| section(a).cmp(&section(b)).into());
            sorted.set_section_sorter(Some(&sections));
            view.set_header_factory(Some(&section_headers()));
            sections
        });
        let selection = gtk::SingleSelection::builder()
            .model(&sorted)
            .autoselect(false)
            .can_unselect(true)
            .build();
        selection.set_selected(gtk::INVALID_LIST_POSITION);
        view.sort_by_column(first.as_ref(), form.order);
        align_titles(&view, &numbers);
        // A click on the name of an app opens it, too.
        view.connect_activate(|view, position| {
            let item = view.model().and_then(|model| model.item(position));
            if let Some(line) = item.and_downcast::<gtk::TreeListRow>() {
                line.set_expanded(!line.is_expanded());
            }
        });
        let page = gtk::ScrolledWindow::builder()
            .child(&view)
            .vexpand(true)
            .build();
        // The widgets of its lines are only there while the page is open.
        page.connect_map({
            let (view, selection) = (view.downgrade(), selection.clone());
            move |_| {
                let Some(view) = view.upgrade() else {
                    return;
                };
                view.set_model(Some(&selection));
                let selected = selection.selected();
                if selected != gtk::INVALID_LIST_POSITION {
                    // After the page has been laid out.
                    glib::idle_add_local_once(move || {
                        let rows = view.model().map_or(0, |model| model.n_items());
                        if selected < rows {
                            view.scroll_to(selected, None, gtk::ListScrollFlags::NONE, None);
                        }
                    });
                }
            }
        });
        page.connect_unmap({
            let view = view.downgrade();
            move |_| {
                if let Some(view) = view.upgrade() {
                    view.set_model(gtk::SelectionModel::NONE);
                }
            }
        });
        Table {
            page,
            view,
            filter,
            text,
            sorters,
            sections,
            selection,
        }
    }

    pub fn set_filter(&self, text: &str) {
        self.text.replace(text.trim().to_lowercase());
        self.filter.changed(gtk::FilterChange::Different);
    }

    /// After new numbers.
    pub fn refresh(&self) {
        // The view would follow its first row to a new place.
        let at_top = self.page.vadjustment().value() < TITLE;
        if let Some(sections) = &self.sections {
            sections.changed(gtk::SorterChange::Different);
        }
        // The one in use passes it on to the table.
        for sorter in &self.sorters {
            sorter.changed(gtk::SorterChange::Different);
        }
        if !self.text.borrow().is_empty() {
            self.filter.changed(gtk::FilterChange::Different);
        }
        if at_top && self.view.model().is_some() && self.selection.n_items() > 0 {
            self.view
                .scroll_to(0, None, gtk::ListScrollFlags::NONE, None);
            // That leaves out the title of the section above the row. Before
            // the layout this does nothing if the list has not moved yet, so
            // it runs again after it.
            for priority in [glib::Priority::HIGH_IDLE, glib::Priority::DEFAULT_IDLE] {
                let scroll = self.page.vadjustment();
                glib::idle_add_local_full(priority, move || {
                    if scroll.value() < TITLE {
                        scroll.set_value(0.0);
                    }
                    glib::ControlFlow::Break
                });
            }
        }
    }

    pub fn selected(&self) -> Option<Row> {
        row_of(&self.selection.selected_item()?)
    }

    pub fn connect_selected(&self, run: impl Fn() + 'static) {
        self.selection.connect_selected_item_notify(move |_| run());
    }

    pub fn focus(&self) {
        self.view.grab_focus();
    }
}

/// Puts the titles of numbers above them, on the right.
fn align_titles(view: &gtk::ColumnView, numbers: &[bool]) {
    let header = view.first_child();
    let mut title = header.and_then(|header| header.first_child());
    for &number in numbers {
        let Some(button) = title else {
            return;
        };
        if let Some(content) = button.first_child().filter(|_| number) {
            // From the right: the title, then the arrow.
            content.set_direction(gtk::TextDirection::Rtl);
            content.set_halign(gtk::Align::Start);
        }
        title = button.next_sibling();
    }
}

fn section(item: &glib::Object) -> Section {
    row_of(item).map_or(Section::Background, |row| row.data().section)
}

fn section_headers() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_bind(|_, header| {
        let Some(header) = header.downcast_ref::<gtk::ListHeader>() else {
            return;
        };
        let section = header.item().map(|item| section(&item));
        let text = section.unwrap_or_default().title();
        let label = gtk::Label::builder().label(text).xalign(0.0).build();
        label.add_css_class("section");
        header.set_child(Some(&label));
    });
    factory
}

/// Makes the cells of a column, and updates them while they are shown.
fn cells<W: IsA<gtk::Widget>>(
    make: impl Fn() -> W + 'static,
    show: impl Fn(&W, &Row, Option<&gtk::TreeListRow>) + Clone + 'static,
) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, cell| {
        if let Some(cell) = cell.downcast_ref::<gtk::ColumnViewCell>() {
            cell.set_child(Some(&make()));
        }
    });
    type Shown = (Row, glib::SignalHandlerId);
    let shown: Rc<RefCell<std::collections::HashMap<gtk::ColumnViewCell, Shown>>> = Rc::default();
    factory.connect_bind({
        let shown = shown.clone();
        move |_, cell| {
            let Some(cell) = cell.downcast_ref::<gtk::ColumnViewCell>() else {
                return;
            };
            let item = cell.item();
            let line = item.and_downcast_ref::<gtk::TreeListRow>().cloned();
            let (Some(row), Some(widget)) = (
                item.as_ref().and_then(row_of),
                cell.child().and_downcast::<W>(),
            ) else {
                return;
            };
            show(&widget, &row, line.as_ref());
            let handler = row.connect_changed({
                let (show, widget) = (show.clone(), widget.downgrade());
                move |row| {
                    if let Some(widget) = widget.upgrade() {
                        show(&widget, row, line.as_ref());
                    }
                }
            });
            shown.borrow_mut().insert(cell.clone(), (row, handler));
        }
    });
    factory.connect_unbind(move |_, cell| {
        if let Some(cell) = cell.downcast_ref::<gtk::ColumnViewCell>()
            && let Some((row, handler)) = shown.borrow_mut().remove(cell)
        {
            row.disconnect(handler);
        }
    });
    factory
}

fn value_column(column: &Column) -> gtk::ColumnViewColumn {
    let (text, heat, number) = (column.text, column.heat, column.number);
    let factory = cells(
        move || {
            gtk::Label::builder()
                .xalign(if number { 1.0 } else { 0.0 })
                .ellipsize(pango::EllipsizeMode::End)
                .css_classes(["value"])
                .build()
        },
        move |label: &gtk::Label, row, _| {
            let data = row.data();
            let text = text(&data);
            if label.label() != text {
                label.set_label(&text);
            }
            let heat = heat(&data);
            for (index, class) in HEAT.iter().enumerate() {
                if index + 1 == heat {
                    label.add_css_class(class);
                } else {
                    label.remove_css_class(class);
                }
            }
        },
    );
    let shown = gtk::ColumnViewColumn::new(Some(column.title), Some(factory));
    match column.width {
        0 => shown.set_expand(true),
        width => shown.set_fixed_width(width),
    }
    shown
}

fn name_column(form: &Form) -> gtk::ColumnViewColumn {
    let tree = form.tree;
    let factory = cells(
        move || {
            let icon = gtk::Image::builder().pixel_size(16).build();
            let name = gtk::Label::builder()
                .xalign(0.0)
                .ellipsize(pango::EllipsizeMode::End)
                .build();
            let count = gtk::Label::builder().css_classes(["count"]).build();
            let line = gtk::Box::builder().spacing(9).css_classes(["name"]).build();
            line.append(&icon);
            line.append(&name);
            line.append(&count);
            gtk::TreeExpander::builder()
                .css_classes(if tree { vec![] } else { vec!["flat"] })
                .child(&line)
                .indent_for_icon(tree)
                .build()
        },
        |expander: &gtk::TreeExpander, row, line| {
            let Some(content) = expander.child() else {
                return;
            };
            let icon = content.first_child();
            let name = icon.as_ref().and_then(|icon| icon.next_sibling());
            let count = name.as_ref().and_then(|name| name.next_sibling());
            let data = row.data();
            let members = data.members.len();
            let process = data.pid.is_some();
            expander.set_hide_expander(process || members < 2 || data.roots.is_empty());
            if expander.list_row().as_ref() != line {
                expander.set_list_row(line);
            }
            if let Some(icon) = icon.and_downcast::<gtk::Image>() {
                icon.set_visible(row.has_icon());
                let shown = data.icon.as_deref();
                let shown = shown.and_then(|icon| gio::Icon::for_string(icon).ok());
                match shown {
                    Some(shown) if icon.gicon().is_some_and(|old| old.equal(Some(&shown))) => {}
                    Some(shown) => icon.set_from_gicon(&shown),
                    None => icon.set_icon_name(Some("emblem-system-symbolic")),
                }
                icon.set_opacity(if data.icon.is_some() { 1.0 } else { 0.45 });
            }
            if let Some(name) = name.and_downcast::<gtk::Label>() {
                name.set_label(&data.name);
                // Also tells apart the many processes of a browser.
                expander.set_tooltip_text(
                    Some(&data.command)
                        .filter(|text| !text.is_empty())
                        .map(|text| text.as_str()),
                );
            }
            if let Some(count) = count.and_downcast::<gtk::Label>() {
                count.set_visible(!process && members > 1);
                count.set_label(&members.to_string());
            }
        },
    );
    let column = gtk::ColumnViewColumn::new(Some("Name"), Some(factory));
    match form.width {
        0 => column.set_expand(true),
        width => column.set_fixed_width(width),
    }
    column
}

/// Holds back new numbers while the mouse button is down, so that no click
/// lands on a row that has just moved.
pub fn watch_press(widget: &impl IsA<gtk::Widget>) -> Rc<Cell<bool>> {
    let pressed = Rc::new(Cell::new(false));
    let events = gtk::EventControllerLegacy::new();
    events.set_propagation_phase(gtk::PropagationPhase::Capture);
    events.connect_event({
        let pressed = pressed.clone();
        move |_, event| {
            match event.event_type() {
                gtk::gdk::EventType::ButtonPress => pressed.set(true),
                gtk::gdk::EventType::ButtonRelease => pressed.set(false),
                _ => {}
            }
            glib::Propagation::Proceed
        }
    });
    widget.add_controller(events);
    pressed
}
