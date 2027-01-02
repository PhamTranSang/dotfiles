//! The lines of a table as GTK needs them: objects that tell when they change.

use std::any::Any;
use std::cell::Ref;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::marker::PhantomData;
use std::time::Duration;

use gtk::prelude::{Cast, ListModelExtManual, ObjectExt};
use gtk::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::Item;

mod imp {
    use std::any::Any;
    use std::cell::{Cell, RefCell};
    use std::sync::OnceLock;

    use gtk::subclass::prelude::{ObjectImpl, ObjectSubclass};
    use gtk::{gio, glib};

    #[derive(Default)]
    pub struct Row {
        /// The `Item` of the app.
        pub data: RefCell<Option<Box<dyn Any>>>,
        pub children: RefCell<Option<gio::ListStore>>,
        /// Of the monotonic clock.
        pub marked: Cell<Option<i64>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Row {
        const NAME: &'static str = "KitTableRow";
        type Type = super::Row;
    }

    impl ObjectImpl for Row {
        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![glib::subclass::Signal::builder("changed").build()])
        }
    }
}

glib::wrapper! {
    pub struct Row(ObjectSubclass<imp::Row>);
}

impl Row {
    fn new<T: Item>(data: T) -> Self {
        let row: Row = glib::Object::new();
        // The tree asks for them as soon as it gets the row.
        if data.has_children() {
            let children = gio::ListStore::new::<Row>();
            row.imp().children.replace(Some(children));
        }
        row.imp().data.replace(Some(Box::new(data)));
        row
    }

    /// What the app has put into the row. All rows of a table have the same type.
    pub fn data<T: Item>(&self) -> Ref<'_, T> {
        Ref::map(self.imp().data.borrow(), |data| {
            let data = data.as_deref().and_then(<dyn Any>::downcast_ref);
            data.expect("a row has the type of its table")
        })
    }

    fn update<T: Item>(&self, data: T) {
        // Most stay the same from one look to the next; so do their cells then.
        if *self.data::<T>() == data {
            return;
        }
        self.imp().data.replace(Some(Box::new(data)));
        self.emit_by_name::<()>("changed", &[]);
    }

    pub(super) fn connect_changed(&self, run: impl Fn(&Row) + 'static) -> glib::SignalHandlerId {
        self.connect_local("changed", false, move |values| {
            if let Some(Ok(row)) = values.first().map(|value| value.get::<Row>()) {
                run(&row);
            }
            None
        })
    }

    /// The rows below this one, for `List::of`.
    pub fn children(&self) -> Option<gio::ListStore> {
        self.imp().children.borrow().clone()
    }

    /// Remembers the time, such as that of a request.
    pub fn mark(&self) {
        self.imp().marked.set(Some(glib::monotonic_time()));
    }

    /// How long ago `mark` was called.
    pub fn since_mark(&self) -> Option<Duration> {
        let marked = self.imp().marked.get()?;
        let micros = glib::monotonic_time() - marked;
        Some(Duration::from_micros(micros.max(0) as u64))
    }

    /// `text` must be in lower case.
    pub(super) fn matches<T: Item>(&self, text: &str, hints: bool) -> bool {
        let data = self.data::<T>();
        let own = data.name().to_lowercase().contains(text)
            || hints && data.hint().to_lowercase().contains(text)
            || data.id().is_some_and(|id| id == text);
        own || self.children().is_some_and(|children| {
            children
                .iter::<Row>()
                .flatten()
                .any(|child| child.matches::<T>(text, hints))
        })
    }
}

/// Keeps the same row for the same thing, so that the selection and the
/// scrolling stay.
pub struct List<K, T> {
    pub store: gio::ListStore,
    rows: HashMap<K, Row>,
    items: PhantomData<T>,
}

impl<K: Eq + Hash + Clone, T: Item> Default for List<K, T> {
    fn default() -> Self {
        Self::of(gio::ListStore::new::<Row>())
    }
}

impl<K: Eq + Hash + Clone, T: Item> List<K, T> {
    /// Fills an empty store.
    pub fn of(store: gio::ListStore) -> Self {
        List {
            store,
            rows: HashMap::new(),
            items: PhantomData,
        }
    }

    pub fn row(&self, key: &K) -> Option<&Row> {
        self.rows.get(key)
    }

    pub fn update(&mut self, items: Vec<(K, T)>) {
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
