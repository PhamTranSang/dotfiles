//! A drop-down list that follows the system and reports only user choices.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::pango::EllipsizeMode;
use gtk::prelude::{AccessibleExtManual, Cast, CastNone, ListItemExt, WidgetExt};

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

pub struct Dropdown {
    pub root: gtk::DropDown,
    shown: RefCell<(Vec<Choice>, String)>,
    syncing: Cell<bool>,
}

impl Dropdown {
    pub fn new(name: &str, on_pick: impl Fn(&str) + 'static) -> Rc<Self> {
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            let label = gtk::Label::builder()
                .xalign(0.0)
                .ellipsize(EllipsizeMode::End)
                .build();
            item.downcast_ref::<gtk::ListItem>()
                .expect("a drop-down has list items")
                .set_child(Some(&label));
        });
        factory.connect_bind(|_, item| {
            let item = item.downcast_ref::<gtk::ListItem>();
            let text = item
                .and_then(|i| i.item())
                .and_downcast::<gtk::StringObject>();
            let label = item.and_then(|i| i.child()).and_downcast::<gtk::Label>();
            if let (Some(text), Some(label)) = (text, label) {
                label.set_text(&text.string());
                label.set_tooltip_text(Some(&text.string()));
            }
        });
        let root = gtk::DropDown::builder()
            .factory(&factory)
            .hexpand(true)
            .build();
        root.update_property(&[gtk::accessible::Property::Label(name)]);
        let dropdown = Rc::new(Self {
            root,
            shown: RefCell::default(),
            syncing: Cell::default(),
        });
        let weak = Rc::downgrade(&dropdown);
        dropdown.root.connect_selected_notify(move |root| {
            let Some(dropdown) = weak.upgrade().filter(|p| !p.syncing.get()) else {
                return;
            };
            let picked = {
                let mut shown = dropdown.shown.borrow_mut();
                let Some(choice) = shown.0.get(root.selected() as usize).cloned() else {
                    return;
                };
                shown.1.clone_from(&choice.id);
                choice.id
            };
            on_pick(&picked);
        });
        dropdown
    }

    pub fn show(&self, choices: &[Choice], current: &str) {
        let (same_choices, same_current) = {
            let shown = self.shown.borrow();
            (shown.0 == choices, shown.1 == current)
        };
        if same_choices && same_current {
            return;
        }
        self.shown.replace((choices.to_vec(), current.to_owned()));
        self.syncing.set(true);
        if !same_choices {
            let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
            self.root.set_model(Some(&gtk::StringList::new(&labels)));
        }
        let selected = choices.iter().position(|c| c.id == current);
        self.root
            .set_selected(selected.map_or(gtk::INVALID_LIST_POSITION, |i| i as u32));
        self.syncing.set(false);
    }
}
