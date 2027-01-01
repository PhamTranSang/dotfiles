//! Wallpaper page: a picture for each monitor.
//!
//! Without one in the settings, `scripts/sway-auto-wallpaper` picks it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use devices::run;
use gtk::prelude::{
    AccessibleExtManual, BoxExt, ButtonExt, Cast, CastNone, FileExt, IsA, WidgetExt,
};
use gtk::{gdk, gdk_pixbuf, gio, glib};
use kit::{sway, ui};

use crate::{Notice, store};

const WIDTH: i32 = 176;
const HEIGHT: i32 = 92;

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
        let outputs = sway::outputs();
        let outputs = outputs.as_array().into_iter().flatten();
        for output in outputs.filter(|output| output["active"] == true) {
            if let Some(name) = output["name"].as_str() {
                let model = output["model"].as_str().unwrap_or_default();
                self.root
                    .append(&ui::label(&format!("{name} \u{b7} {model}"), &["section"]));
                self.root.append(&self.card(name));
            }
        }
        self.root.append(&ui::label(
            "Automatic takes the Arch picture that fits the shape of the monitor. \
             The lock screen always shows that one.",
            &["dim"],
        ));
    }

    fn card(self: &Rc<Self>, output: &str) -> gtk::Box {
        let current = store::get(&key(output)).and_then(|value| path_of(&value));
        let mut pictures = pictures(&store::directory().join("backgrounds"));
        if let Some(current) = current
            .clone()
            .filter(|current| !pictures.contains(current))
        {
            pictures.push(current);
        }
        let flow = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(8)
            .homogeneous(true)
            .halign(gtk::Align::Start)
            .column_spacing(6)
            .row_spacing(6)
            .build();
        let automatic = ui::label("Automatic", &["automatic", "muted"]);
        automatic.set_xalign(0.5);
        automatic.set_size_request(WIDTH, HEIGHT);
        flow.append(&self.tile(output, &automatic, None, current.is_none()));
        for picture in pictures {
            let chosen = current.as_ref() == Some(&picture);
            let image = gtk::Picture::builder()
                .content_fit(gtk::ContentFit::Cover)
                .overflow(gtk::Overflow::Hidden)
                .build();
            image.set_paintable(small(&picture).as_ref());
            // The frame sets the size: a picture would ask for its own width.
            let frame = gtk::Box::builder()
                .width_request(WIDTH)
                .height_request(HEIGHT)
                .build();
            let tile = gtk::Overlay::builder().child(&frame).build();
            tile.add_overlay(&image);
            flow.append(&self.tile(output, &tile, Some(picture), chosen));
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

    fn tile(
        self: &Rc<Self>,
        output: &str,
        child: &impl IsA<gtk::Widget>,
        picture: Option<PathBuf>,
        chosen: bool,
    ) -> gtk::Button {
        let name = match &picture {
            Some(picture) => picture.file_name().unwrap_or_default().to_string_lossy(),
            None => "Automatic".into(),
        };
        let button = gtk::Button::builder()
            .child(child)
            .tooltip_text(&*name)
            .halign(gtk::Align::Start)
            .css_classes(["picture"])
            .build();
        button.update_property(&[gtk::accessible::Property::Label(&name)]);
        ui::set_class(&button, "selected", chosen);
        let (this, output) = (Rc::downgrade(self), output.to_owned());
        button.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                let result = this.set(&output, picture.as_deref());
                this.reload();
                this.notice.report(result);
            }
        });
        button
    }

    fn set(&self, output: &str, picture: Option<&Path>) -> Result<(), String> {
        let Some(picture) = picture else {
            store::set(&key(output), None)?;
            let script = store::directory().join("scripts/sway-auto-wallpaper");
            let script = script.to_string_lossy().into_owned();
            glib::spawn_future_local(async move { run(&[&script]).await });
            return Ok(());
        };
        let value = value_of(picture)?;
        sway::run(&format!("{} {value}", key(output)))?;
        store::set(&key(output), Some(&value))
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
                let result = this.set(&output, Some(&path));
                this.reload();
                this.notice.report(result);
            }
        });
    }
}

fn key(output: &str) -> String {
    format!("output {output} bg")
}

/// Sway expands what stands in the config, like a shell.
fn value_of(picture: &Path) -> Result<String, String> {
    let path = picture.to_str().unwrap_or("\n");
    if path.contains(['"', '\'', '\\', '$', '`', '*', '?', '[', ';', '\n']) {
        return Err(
            "Rename the picture first: its name or folder has signs that Sway cannot read".into(),
        );
    }
    Ok(format!("\"{path}\" fill"))
}

fn path_of(value: &str) -> Option<PathBuf> {
    let (path, _) = value.strip_prefix('"')?.split_once('"')?;
    Some(path.into())
}

fn pictures(directory: &Path) -> Vec<PathBuf> {
    let files = directory.read_dir().into_iter().flatten().flatten();
    let mut pictures: Vec<PathBuf> = files
        .map(|file| file.path())
        .filter(|path| {
            let kind = path.extension().and_then(|kind| kind.to_str());
            kind.is_some_and(|kind| {
                ["png", "jpg", "jpeg", "webp"].contains(&kind.to_lowercase().as_str())
            })
        })
        .collect();
    pictures.sort();
    pictures
}

fn small(picture: &Path) -> Option<gdk::Texture> {
    let small = gdk_pixbuf::Pixbuf::from_file_at_scale(picture, 2 * WIDTH, 2 * HEIGHT, true);
    small.ok().map(|small| gdk::Texture::for_pixbuf(&small))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{path_of, value_of};

    #[test]
    fn keeps_the_path() {
        let path = Path::new("/home/me/my pictures/a.png");
        let value = value_of(path).unwrap();
        assert_eq!(value, "\"/home/me/my pictures/a.png\" fill");
        assert_eq!(path_of(&value).as_deref(), Some(path));
        assert!(value_of(Path::new("/a$(b).png")).is_err());
        assert_eq!(path_of("none"), None);
    }
}
