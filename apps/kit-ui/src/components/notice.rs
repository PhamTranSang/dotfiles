//! The line at the bottom of a window, for what went wrong.

use gtk::prelude::WidgetExt;

use super::text::wide_label;

/// Hidden while there is nothing to say. Clones show the same line.
#[derive(Clone)]
pub struct Notice {
    pub root: gtk::Label,
}

impl Default for Notice {
    fn default() -> Self {
        let notice = Notice {
            root: wide_label("", &["foot", "error"]),
        };
        notice.show("");
        notice
    }
}

impl Notice {
    pub fn show(&self, text: &str) {
        self.root.set_text(text);
        self.root.set_visible(!text.is_empty());
    }

    pub fn report(&self, result: Result<(), String>) {
        self.show(&result.err().unwrap_or_default());
    }
}
