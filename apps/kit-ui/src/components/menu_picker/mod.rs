//! A button that opens a long list with icons and a filter.

use std::rc::Rc;

use gtk::gio;
use gtk::prelude::{BoxExt, Cast, EditableExt, ListBoxRowExt, ObjectExt, PopoverExt, WidgetExt};

use super::entry::search;
use super::text::wide_label;
use crate::layout::{hbox, scroll, vbox};

pub struct MenuItem {
    pub name: String,
    pub icon: Option<gio::Icon>,
}

/// `items` runs each time the list opens, `pick` with the index of the chosen one.
pub fn menu_picker(
    text: &str,
    items: impl Fn() -> Vec<MenuItem> + 'static,
    pick: impl Fn(usize) + 'static,
) -> gtk::MenuButton {
    let button = gtk::MenuButton::builder()
        .label(text)
        .halign(gtk::Align::Start)
        .css_classes(["menu-picker"])
        .build();
    let pick = Rc::new(pick);
    button.set_create_popup_func(move |button| {
        button.set_popover(Some(&list(&items(), pick.clone())));
    });
    button
}

fn list(items: &[MenuItem], pick: Rc<impl Fn(usize) + 'static>) -> gtk::Popover {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["menu-items"])
        .build();
    for item in items {
        let icon = gtk::Image::builder().pixel_size(20).build();
        if let Some(shown) = &item.icon {
            icon.set_from_gicon(shown);
        }
        let name = wide_label(&item.name, &[]);
        list.append(&hbox(10, &[icon.upcast_ref(), name.upcast_ref()]));
    }
    let search = search();
    let names: Vec<String> = items.iter().map(|item| item.name.to_lowercase()).collect();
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
    // Enter takes the first one that is left.
    search.connect_activate({
        let list = list.downgrade();
        move |_| {
            let rows = list.upgrade().into_iter();
            let mut rows = rows.flat_map(|list| (0..).map_while(move |at| list.row_at_index(at)));
            if let Some(row) = rows.find(|row| row.is_child_visible()) {
                row.activate();
            }
        }
    });
    let scroll = scroll(&list);
    scroll.set_min_content_width(280);
    scroll.set_min_content_height(300);
    let content = vbox(6);
    content.append(&search);
    content.append(&scroll);
    let popover = gtk::Popover::builder().child(&content).build();
    popover.set_has_arrow(false);
    popover.set_halign(gtk::Align::Start);
    list.connect_row_activated({
        let popover = popover.downgrade();
        move |_, row| {
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
            pick(row.index() as usize);
        }
    });
    popover
}
