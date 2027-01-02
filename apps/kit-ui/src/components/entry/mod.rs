//! Fields to type in.

use gtk::prelude::AccessibleExtManual;

/// `name` says what belongs here, for those who do not see the window.
pub fn entry(name: &str, placeholder: &str) -> gtk::Entry {
    let entry = gtk::Entry::builder().placeholder_text(placeholder).build();
    entry.update_property(&[gtk::accessible::Property::Label(name)]);
    entry
}

pub fn password() -> gtk::PasswordEntry {
    gtk::PasswordEntry::builder()
        .placeholder_text("Password")
        .build()
}

/// Filters a list.
pub fn search() -> gtk::SearchEntry {
    gtk::SearchEntry::builder()
        .placeholder_text("Filter")
        .build()
}
