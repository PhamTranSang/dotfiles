//! A table that sorts, filters and groups its rows, and can open them like a tree.
//!
//! The app describes its rows with `Item` and its columns with `Column`, and
//! keeps the rows up to date with a `List`.

mod cells;
mod row;

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::marker::PhantomData;
use std::rc::Rc;

use gtk::prelude::{
    AdjustmentExt, Cast, CastNone, EventControllerExt, FilterExt, IsA, ListModelExt, ObjectExt,
    SorterExt, WidgetExt,
};
use gtk::{gio, glib};

use cells::{align_titles, name_column, section_headers, value_column};
pub use row::{List, Row};

/// About the height of a section title. A list moved by less is at its top.
const TITLE: f64 = 40.0;

/// What a row shows in the column with the name, and where it belongs.
pub trait Item: PartialEq + 'static {
    fn name(&self) -> &str;

    /// More about it, shown when the mouse rests there. May be empty.
    fn hint(&self) -> &str;

    /// Also finds the row in the filter, but only as a whole.
    fn id(&self) -> Option<String>;

    fn icon(&self) -> Icon<'_>;

    /// Beside the name.
    fn count(&self) -> Option<usize>;

    /// Whether rows can be below it. This never changes.
    fn has_children(&self) -> bool;

    /// Whether there are some to show now.
    fn opens(&self) -> bool;

    fn section(&self) -> Section;
}

pub enum Icon<'a> {
    Hidden,
    /// A faint gear, for what has no icon of its own.
    Unknown,
    /// As `gio::Icon` writes it.
    Known(&'a str),
}

/// Rows with the same one stand together, below its title.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Section {
    /// The lowest is the first.
    pub rank: u8,
    pub title: &'static str,
}

pub struct Column<T> {
    pub title: &'static str,
    /// 0 takes the space that is left.
    pub width: i32,
    /// Numbers are on the right.
    pub number: bool,
    pub text: fn(&T) -> String,
    /// How much the cell stands out, from 0 to 4.
    pub heat: fn(&T) -> usize,
    pub compare: fn(&T, &T) -> Ordering,
}

/// What a table shows besides its columns.
pub struct TableStyle {
    /// Rows open to show those below them.
    pub tree: bool,
    pub sections: bool,
    /// Of the name; 0 takes the space that is left.
    pub width: i32,
    /// Sorted by this column at first.
    pub first: &'static str,
    pub order: gtk::SortType,
}

pub struct Table<T> {
    pub root: gtk::ScrolledWindow,
    view: gtk::ColumnView,
    filter: gtk::CustomFilter,
    text: Rc<RefCell<String>>,
    sorters: Vec<gtk::CustomSorter>,
    sections: Option<gtk::CustomSorter>,
    selection: gtk::SingleSelection,
    items: PhantomData<T>,
}

/// The row of an item, which the tree wraps.
fn row_of(item: &glib::Object) -> Option<Row> {
    match item.downcast_ref::<gtk::TreeListRow>() {
        Some(line) => line.item().and_downcast(),
        None => item.clone().downcast().ok(),
    }
}

impl<T: Item> Table<T> {
    /// Shows the store of a `List`. The filter also looks at the hints, except in
    /// a tree.
    pub fn new<const N: usize>(
        store: &gio::ListStore,
        style: TableStyle,
        columns: [Column<T>; N],
    ) -> Self {
        let tree = style.tree;
        let text = Rc::new(RefCell::new(String::new()));
        let filter = gtk::CustomFilter::new({
            let text = text.clone();
            move |row| {
                let text = text.borrow();
                let row = row.downcast_ref::<Row>();
                text.is_empty() || row.is_some_and(|row| row.matches::<T>(&text, !tree))
            }
        });
        let found = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
        let view = gtk::ColumnView::builder()
            .show_column_separators(false)
            .show_row_separators(false)
            .build();
        let mut sorters = Vec::new();
        let mut add = |column: gtk::ColumnViewColumn, compare: fn(&T, &T) -> Ordering| {
            let sorter = gtk::CustomSorter::new(move |a, b| {
                let (Some(a), Some(b)) = (a.downcast_ref::<Row>(), b.downcast_ref::<Row>()) else {
                    return gtk::Ordering::Equal;
                };
                let (a, b) = (a.data::<T>(), b.data::<T>());
                compare(&a, &b).into()
            });
            column.set_sorter(Some(&sorter));
            column.set_resizable(true);
            view.append_column(&column);
            sorters.push(sorter);
        };
        add(name_column::<T>(&style), by_name::<T>);
        let mut first = None;
        // The name comes first.
        let numbers: Vec<bool> = std::iter::once(false)
            .chain(columns.iter().map(|column| column.number))
            .collect();
        for column in columns {
            let shown = value_column(&column);
            if column.title == style.first {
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
        let sections = style.sections.then(|| {
            let sections =
                gtk::CustomSorter::new(|a, b| section::<T>(a).cmp(&section::<T>(b)).into());
            sorted.set_section_sorter(Some(&sections));
            view.set_header_factory(Some(&section_headers::<T>()));
            sections
        });
        let selection = gtk::SingleSelection::builder()
            .model(&sorted)
            .autoselect(false)
            .can_unselect(true)
            .build();
        selection.set_selected(gtk::INVALID_LIST_POSITION);
        view.sort_by_column(first.as_ref(), style.order);
        align_titles(&view, &numbers);
        // A click on the name of an app opens it, too.
        view.connect_activate(|view, position| {
            let item = view.model().and_then(|model| model.item(position));
            if let Some(line) = item.and_downcast::<gtk::TreeListRow>() {
                line.set_expanded(!line.is_expanded());
            }
        });
        let root = gtk::ScrolledWindow::builder()
            .child(&view)
            .vexpand(true)
            .build();
        // The widgets of its lines are only there while the page is open.
        root.connect_map({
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
        root.connect_unmap({
            let view = view.downgrade();
            move |_| {
                if let Some(view) = view.upgrade() {
                    view.set_model(gtk::SelectionModel::NONE);
                }
            }
        });
        Table {
            root,
            view,
            filter,
            text,
            sorters,
            sections,
            selection,
            items: PhantomData,
        }
    }

    pub fn set_filter(&self, text: &str) {
        self.text.replace(text.trim().to_lowercase());
        self.filter.changed(gtk::FilterChange::Different);
    }

    /// After new numbers.
    pub fn refresh(&self) {
        // The view would follow its first row to a new place.
        let at_top = self.root.vadjustment().value() < TITLE;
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
                let scroll = self.root.vadjustment();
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

fn section<T: Item>(item: &glib::Object) -> Option<Section> {
    row_of(item).map(|row| row.data::<T>().section())
}

fn by_name<T: Item>(a: &T, b: &T) -> Ordering {
    a.name().to_lowercase().cmp(&b.name().to_lowercase())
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
