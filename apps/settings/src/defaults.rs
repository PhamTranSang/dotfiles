//! Default apps page: which app opens which files.

use std::rc::Rc;

use devices::{Choice, Picker};
use gtk::gio;
use gtk::prelude::{AppInfoExt, BoxExt, WidgetExt};
use kit::ui;

use crate::Notice;

/// The first type decides what is shown.
const KINDS: [(&str, &[&str]); 7] = [
    (
        "Web browser",
        &[
            "x-scheme-handler/https",
            "x-scheme-handler/http",
            "text/html",
            "application/xhtml+xml",
        ],
    ),
    ("File manager", &["inode/directory"]),
    ("Text", &["text/plain", "text/markdown"]),
    (
        "Pictures",
        &[
            "image/png",
            "image/jpeg",
            "image/webp",
            "image/gif",
            "image/bmp",
            "image/tiff",
        ],
    ),
    ("PDF", &["application/pdf"]),
    (
        "Video",
        &[
            "video/mp4",
            "video/x-matroska",
            "video/webm",
            "video/quicktime",
            "video/x-msvideo",
        ],
    ),
    (
        "Music",
        &[
            "audio/mpeg",
            "audio/flac",
            "audio/ogg",
            "audio/mp4",
            "audio/x-wav",
        ],
    ),
];

pub struct Defaults {
    pub root: gtk::Box,
    pickers: Vec<Rc<Picker>>,
}

impl Defaults {
    pub fn new(notice: &Notice) -> Rc<Self> {
        let root = ui::vbox(8);
        root.append(&ui::label("Open with", &["section"]));
        let card = ui::card(&[]);
        let pickers = KINDS.map(|(name, types)| {
            let notice = notice.clone();
            let picker = Picker::new(name, move |id| notice.report(set(id, types)));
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
            let current = gio::AppInfo::default_for_type(types[0], false);
            let current = current.and_then(|app| app.id()).unwrap_or_default();
            let mut choices: Vec<Choice> = gio::AppInfo::all_for_type(types[0])
                .iter()
                .filter_map(|app| {
                    Some(Choice {
                        id: app.id()?.into(),
                        label: app.name().into(),
                    })
                })
                .collect();
            choices.sort_by_key(|choice| choice.label.to_lowercase());
            choices.dedup();
            picker.root.set_sensitive(!choices.is_empty());
            picker.show(&choices, &current);
        }
    }
}

fn set(id: &str, types: &[&str]) -> Result<(), String> {
    let apps = gio::AppInfo::all();
    let app = apps.iter().find(|app| app.id().as_deref() == Some(id));
    let app = app.ok_or("This app is gone")?;
    types.iter().try_for_each(|kind| {
        app.set_as_default_for_type(kind)
            .map_err(|error| error.message().to_owned())
    })
}
