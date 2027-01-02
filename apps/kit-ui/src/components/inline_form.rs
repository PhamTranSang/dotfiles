//! Keeps a small form open below a row of a list.
//!
//! The lists are rebuilt whenever something changes; the form is kept, so that
//! typed text and the keyboard focus survive.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::{
    BoxExt, Cast, CastNone, DisplayExt, NativeExt, ObjectExt, RootExt, SeatExt, SurfaceExt,
    WidgetExt,
};

#[derive(Default)]
pub struct InlineForm {
    current: RefCell<Option<(String, gtk::Box)>>,
    /// Changes with every open and close, to notice that a redraw is needed.
    version: Cell<u32>,
    waiting: Rc<Cell<bool>>,
}

impl InlineForm {
    pub fn open(&self, key: &str, form: &gtk::Box) {
        self.current.replace(Some((key.to_owned(), form.clone())));
        self.version.set(self.version.get() + 1);
    }

    pub fn close(&self) {
        if self.current.take().is_some() {
            self.version.set(self.version.get() + 1);
        }
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.current
            .borrow()
            .as_ref()
            .is_some_and(|(open, _)| open == key)
    }

    pub fn version(&self) -> u32 {
        self.version.get()
    }

    /// Whether a rebuild must wait, in which case `retry` runs a little later.
    ///
    /// Rebuilding between the press and the release of the mouse button loses
    /// the click, and moving the form closes its drop-down list.
    pub fn postpone(&self, lists: &gtk::Box, retry: impl FnOnce() + 'static) -> bool {
        let list_is_open = self
            .current
            .borrow()
            .as_ref()
            .is_some_and(|(_, form)| has_open_popover(form.upcast_ref()));
        if !list_is_open && !button_is_down(lists) {
            return false;
        }
        if !self.waiting.replace(true) {
            let waiting = self.waiting.clone();
            glib::timeout_add_local_once(Duration::from_millis(50), move || {
                waiting.set(false);
                retry();
            });
        }
        true
    }

    /// Adds the form to `list` if it belongs to the row `key`.
    pub fn place(&self, key: &str, list: &gtk::Box) {
        if let Some((open, form)) = &*self.current.borrow()
            && open == key
        {
            if let Some(parent) = form.parent().and_downcast::<gtk::Box>() {
                parent.remove(form);
            }
            list.append(form);
        }
    }

    /// Rebuilds `lists` and returns the focus to the form if it was there.
    pub fn keep_focus(&self, lists: &gtk::Box, rebuild: impl FnOnce()) {
        let focus = self.current.borrow().as_ref().and_then(|(_, form)| {
            let focus = form.root()?.focus()?;
            focus.is_ancestor(form).then_some(focus)
        });
        // Otherwise GTK moves it from the removed button to some other widget.
        if let Some(root) = lists.root()
            && root.focus().is_some_and(|focus| focus.is_ancestor(lists))
        {
            root.set_focus(None::<&gtk::Widget>);
        }
        rebuild();
        if let Some(focus) = focus
            && focus.root().is_some()
        {
            match focus.downcast_ref::<gtk::Text>() {
                // A plain focus would select the text, and typing replace it.
                Some(text) => text.grab_focus_without_selecting(),
                None => focus.grab_focus(),
            };
        }
    }
}

fn button_is_down(widget: &gtk::Box) -> bool {
    let pointer = widget.display().default_seat().and_then(|s| s.pointer());
    let surface = widget.native().and_then(|native| native.surface());
    let (Some(pointer), Some(surface)) = (pointer, surface) else {
        return false;
    };
    surface
        .device_position(&pointer)
        .is_some_and(|(_, _, state)| state.contains(gtk::gdk::ModifierType::BUTTON1_MASK))
}

fn has_open_popover(widget: &gtk::Widget) -> bool {
    std::iter::successors(widget.first_child(), |child| child.next_sibling())
        .any(|child| (child.is::<gtk::Popover>() && child.is_mapped()) || has_open_popover(&child))
}
