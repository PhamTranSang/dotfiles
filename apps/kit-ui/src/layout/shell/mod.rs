//! A window with a list of pages on the left.

use std::rc::Rc;

use gtk::prelude::{
    BoxExt, Cast, EventControllerExt, GtkWindowExt, IsA, ListBoxRowExt, ObjectExt, WidgetExt,
};
use gtk::{gdk, glib};

use super::{hbox, vbox};
use crate::components::text::{label, wide_label};

/// An entry of the list.
#[derive(Clone, Copy)]
pub struct Page {
    /// For the code and the command line.
    pub name: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
}

pub struct Shell {
    pub window: gtk::ApplicationWindow,
    /// Below the list of pages is room for more.
    pub side: gtk::Box,
    /// Beside the title is room for buttons.
    pub tools: gtk::Box,
    /// Holds the tools and the pages.
    pub content: gtk::Box,
    top: gtk::WindowHandle,
    title: gtk::Label,
    stack: gtk::Stack,
    list: gtk::ListBox,
    pages: &'static [Page],
}

impl Shell {
    /// The mouse moves the window by the list and by the line with the title.
    /// Ctrl+W and Ctrl+Q close the window, Ctrl+1 and so on show a page.
    pub fn new(
        app: &gtk::Application,
        title: &str,
        size: (i32, i32),
        pages: &'static [Page],
    ) -> Rc<Self> {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .css_classes(["pages"])
            .build();
        for page in pages {
            list.append(&hbox(
                10,
                &[
                    label(page.icon, &["icon"]).upcast_ref(),
                    label(page.title, &[]).upcast_ref(),
                ],
            ));
        }
        let side = vbox(0);
        side.add_css_class("side");
        side.append(&list);

        let heading = wide_label("", &["title"]);
        let tools = hbox(8, &[heading.upcast_ref()]);
        tools.add_css_class("tools");
        let stack = gtk::Stack::builder().vexpand(true).build();
        let content = vbox(0);
        content.set_hexpand(true);
        content.set_overflow(gtk::Overflow::Hidden);
        content.add_css_class("content");
        let top = gtk::WindowHandle::builder().child(&tools).build();
        content.append(&top);
        content.append(&stack);
        let edge = gtk::WindowHandle::builder().child(&side).build();
        let whole = hbox(0, &[edge.upcast_ref(), content.upcast_ref()]);

        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title(title)
            .default_width(size.0)
            .default_height(size.1)
            .decorated(false)
            .child(&whole)
            .build();
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed({
            let (window, list) = (window.downgrade(), list.downgrade());
            move |_, key, _, modifiers| {
                if !modifiers.contains(gdk::ModifierType::CONTROL_MASK) {
                    return glib::Propagation::Proceed;
                }
                let digit = key.to_unicode().and_then(|key| key.to_digit(10));
                match (key, digit, window.upgrade(), list.upgrade()) {
                    (gdk::Key::w | gdk::Key::q, _, Some(window), _) => window.close(),
                    (_, Some(digit @ 1..), _, Some(list)) => {
                        list.select_row(list.row_at_index(digit as i32 - 1).as_ref());
                    }
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            }
        });
        window.add_controller(keys);
        Rc::new(Shell {
            window,
            side,
            tools,
            content,
            top,
            title: heading,
            stack,
            list,
            pages,
        })
    }

    pub fn add(&self, name: &str, page: &impl IsA<gtk::Widget>) {
        self.stack.add_named(page, Some(name));
    }

    /// A page that scrolls and has the margins of one. Returns its frame, for
    /// `fill_page`: an app may make the content when the page is first shown.
    pub fn add_scrolling(&self, name: &str) -> gtk::ScrolledWindow {
        let frame = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        self.add(name, &frame);
        frame
    }

    /// A line at the bottom.
    pub fn set_foot(&self, children: &[&gtk::Widget]) {
        let foot = hbox(12, children);
        foot.add_css_class("foot");
        self.content.append(&foot);
    }

    /// For a question about the page: between the title and the page.
    pub fn add_below_title(&self, widget: &impl IsA<gtk::Widget>) {
        self.content.insert_child_after(widget, Some(&self.top));
    }

    /// Calls `show` after every change of the page.
    pub fn connect_page(&self, show: impl Fn(&'static str) + 'static) {
        let (stack, title) = (self.stack.clone(), self.title.clone());
        let pages = self.pages;
        self.list.connect_row_selected(move |_, row| {
            if let Some(page) = row.and_then(|row| pages.get(row.index() as usize)) {
                stack.set_visible_child_name(page.name);
                title.set_label(page.title);
                show(page.name);
            }
        });
    }

    pub fn select(&self, name: &str) {
        let index = self.pages.iter().position(|page| page.name == name);
        if let Some(index) = index {
            let row = self.list.row_at_index(index as i32);
            self.list.select_row(row.as_ref());
        }
    }

    pub fn shows(&self, name: &str) -> bool {
        self.stack.visible_child_name().as_deref() == Some(name)
    }
}

/// Puts the content into a frame of `Shell::add_scrolling`.
pub fn fill_page(frame: &gtk::ScrolledWindow, content: &gtk::Box) {
    content.add_css_class("page");
    frame.set_child(Some(content));
}
