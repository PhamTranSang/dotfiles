//! Default apps page: which app opens which files.

use std::rc::Rc;

use gtk::prelude::{BoxExt, WidgetExt};
use kit_ui::{self as ui, Choice, Dropdown, Notice};

use crate::services::defaults::{self, KINDS};

pub struct Defaults {
    pub root: gtk::Box,
    pickers: Vec<Rc<Dropdown>>,
}

impl Defaults {
    pub fn new(notice: &Notice) -> Rc<Self> {
        let root = ui::vbox(8);
        root.append(&ui::label("Open with", &["section"]));
        let card = ui::card(&[]);
        let pickers = KINDS.map(|(name, types)| {
            let notice = notice.clone();
            let picker = Dropdown::new(name, move |id| notice.report(defaults::set(id, types)));
            picker.root.set_hexpand(false);
            picker.root.set_size_request(260, -1);
            card.append(&ui::setting(name, "", &picker.root));
            picker
        });
        root.append(&card);
        Rc::new(Defaults {
            root,
            pickers: pickers.into(),
        })
    }

    pub fn reload(&self) {
        for (picker, (_, types)) in self.pickers.iter().zip(KINDS) {
            let choices: Vec<Choice> = defaults::apps(types)
                .into_iter()
                .map(|app| Choice {
                    id: app.id,
                    label: app.name,
                })
                .collect();
            picker.root.set_sensitive(!choices.is_empty());
            picker.show(&choices, &defaults::current(types));
        }
    }
}
