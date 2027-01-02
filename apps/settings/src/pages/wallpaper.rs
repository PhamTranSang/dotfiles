//! Wallpaper page: a picture for each monitor.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, Cast, CastNone, FileExt, WidgetExt};
use gtk::{gdk, gdk_pixbuf, gio, glib};
use kit_ui::{self as ui, Notice};

use crate::services::{monitors, wallpaper};

/// Of a picture in the list.
const SIZE: (i32, i32) = (176, 92);

pub struct Wallpaper {
    pub root: gtk::Box,
    notice: Notice,
}

impl Wallpaper {
    pub fn new(notice: &Notice) -> Rc<Self> {
        Rc::new(Wallpaper {
            root: ui::vbox(8),
            notice: notice.clone(),
        })
    }

    pub fn reload(self: &Rc<Self>) {
        ui::clear(&self.root);
        for (name, model) in monitors::names() {
            self.root
                .append(&ui::label(&format!("{name} \u{b7} {model}"), &["section"]));
            self.root.append(&self.card(&name));
        }
        self.root.append(&ui::label(
            "Automatic takes the Arch picture that fits the shape of the monitor. \
             The lock screen always shows that one.",
            &["dim"],
        ));
    }

    fn card(self: &Rc<Self>, output: &str) -> gtk::Box {
        let current = wallpaper::current(output);
        let mut pictures = wallpaper::pictures();
        if let Some(current) = current
            .clone()
            .filter(|current| !pictures.contains(current))
        {
            pictures.push(current);
        }
        let flow = ui::gallery(6);
        let automatic = ui::text_thumbnail("Automatic", SIZE);
        flow.append(&self.choice(automatic, output, None, current.is_none()));
        for picture in pictures {
            let chosen = current.as_ref() == Some(&picture);
            let button = {
                let name = picture.file_name().unwrap_or_default().to_string_lossy();
                ui::thumbnail(&name, small(&picture).as_ref(), SIZE)
            };
            flow.append(&self.choice(button, output, Some(picture), chosen));
        }
        let other = ui::action("Choose a picture\u{2026}", {
            let (this, output) = (Rc::downgrade(self), output.to_owned());
            move || {
                if let Some(this) = this.upgrade() {
                    this.choose(&output);
                }
            }
        });
        other.set_halign(gtk::Align::Start);
        ui::card(&[flow.upcast_ref(), other.upcast_ref()])
    }

    fn choice(
        self: &Rc<Self>,
        button: gtk::Button,
        output: &str,
        picture: Option<PathBuf>,
        chosen: bool,
    ) -> gtk::Button {
        ui::set_class(&button, "selected", chosen);
        let (this, output) = (Rc::downgrade(self), output.to_owned());
        button.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                let result = wallpaper::set(&output, picture.as_deref());
                this.reload();
                this.notice.report(result);
            }
        });
        button
    }

    fn choose(self: &Rc<Self>, output: &str) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Pictures"));
        for kind in ["image/png", "image/jpeg", "image/webp"] {
            filter.add_mime_type(kind);
        }
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder()
            .title("Choose a wallpaper")
            .filters(&filters)
            .build();
        let window = self.root.root().and_downcast::<gtk::Window>();
        let (this, output) = (self.clone(), output.to_owned());
        glib::spawn_future_local(async move {
            // An error means that the dialog was closed.
            let Ok(file) = dialog.open_future(window.as_ref()).await else {
                return;
            };
            if let Some(path) = file.path() {
                let result = wallpaper::set(&output, Some(&path));
                this.reload();
                this.notice.report(result);
            }
        });
    }
}

fn small(picture: &Path) -> Option<gdk::Texture> {
    let small = gdk_pixbuf::Pixbuf::from_file_at_scale(picture, 2 * SIZE.0, 2 * SIZE.1, true);
    small.ok().map(|small| gdk::Texture::for_pixbuf(&small))
}
