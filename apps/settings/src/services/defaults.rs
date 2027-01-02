//! Which app opens which files.

use gtk::gio;
use gtk::prelude::AppInfoExt;

/// The first type decides what is shown.
pub const KINDS: [(&str, &[&str]); 7] = [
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

#[derive(PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
}

/// The ID of the app that opens them now, or nothing.
pub fn current(types: &[&str]) -> String {
    let app = gio::AppInfo::default_for_type(types[0], false);
    app.and_then(|app| app.id()).unwrap_or_default().into()
}

/// All that can open them.
pub fn apps(types: &[&str]) -> Vec<App> {
    let mut apps: Vec<App> = gio::AppInfo::all_for_type(types[0])
        .iter()
        .filter_map(|app| {
            Some(App {
                id: app.id()?.into(),
                name: app.name().into(),
            })
        })
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps.dedup();
    apps
}

pub fn set(id: &str, types: &[&str]) -> Result<(), String> {
    let apps = gio::AppInfo::all();
    let app = apps.iter().find(|app| app.id().as_deref() == Some(id));
    let app = app.ok_or("This app is gone")?;
    types.iter().try_for_each(|kind| {
        app.set_as_default_for_type(kind)
            .map_err(|error| error.message().to_owned())
    })
}
