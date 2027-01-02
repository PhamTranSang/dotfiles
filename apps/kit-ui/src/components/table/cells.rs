//! The cells of the tables, and the titles above them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gtk::prelude::{BoxExt, Cast, CastNone, IconExt, IsA, ObjectExt, WidgetExt};
use gtk::{gio, glib, pango};

use super::{Column, Icon, Item, Row, TableStyle, row_of, section};

/// Shades for cells that stand out.
const HEAT: [&str; 4] = ["heat1", "heat2", "heat3", "heat4"];

/// Puts the titles of numbers above them, on the right.
pub(super) fn align_titles(view: &gtk::ColumnView, numbers: &[bool]) {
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

pub(super) fn section_headers<T: Item>() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_bind(|_, header| {
        let Some(header) = header.downcast_ref::<gtk::ListHeader>() else {
            return;
        };
        let section = header.item().and_then(|item| section::<T>(&item));
        let text = section.map_or("", |section| section.title);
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
    let shown: Rc<RefCell<HashMap<gtk::ColumnViewCell, Shown>>> = Rc::default();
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

pub(super) fn value_column<T: Item>(column: &Column<T>) -> gtk::ColumnViewColumn {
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
            let data = row.data::<T>();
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

pub(super) fn name_column<T: Item>(style: &TableStyle) -> gtk::ColumnViewColumn {
    let tree = style.tree;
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
            let data = row.data::<T>();
            expander.set_hide_expander(!data.opens());
            if expander.list_row().as_ref() != line {
                expander.set_list_row(line);
            }
            if let Some(icon) = icon.and_downcast::<gtk::Image>() {
                let shown = match data.icon() {
                    Icon::Hidden | Icon::Unknown => None,
                    Icon::Known(name) => Some(name),
                };
                icon.set_visible(!matches!(data.icon(), Icon::Hidden));
                icon.set_opacity(if shown.is_some() { 1.0 } else { 0.45 });
                match shown.and_then(|name| gio::Icon::for_string(name).ok()) {
                    Some(shown) if icon.gicon().is_some_and(|old| old.equal(Some(&shown))) => {}
                    Some(shown) => icon.set_from_gicon(&shown),
                    None => icon.set_icon_name(Some("emblem-system-symbolic")),
                }
            }
            if let Some(name) = name.and_downcast::<gtk::Label>() {
                name.set_label(data.name());
                expander.set_tooltip_text(Some(data.hint()).filter(|hint| !hint.is_empty()));
            }
            if let Some(count) = count.and_downcast::<gtk::Label>() {
                let shown = data.count();
                count.set_visible(shown.is_some());
                count.set_label(&shown.unwrap_or_default().to_string());
            }
        },
    );
    let column = gtk::ColumnViewColumn::new(Some("Name"), Some(factory));
    match style.width {
        0 => column.set_expand(true),
        width => column.set_fixed_width(width),
    }
    column
}
