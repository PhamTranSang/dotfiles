//! The panel: volume, network and Bluetooth.

use std::process::Command;
use std::rc::Rc;

use devices::{Audio, Bluetooth, Network};
use gtk::prelude::{ApplicationExt, BoxExt, WidgetExt};
use kit_ui as ui;

use super::popups;

pub fn open(app: &gtk::Application) -> Rc<Audio> {
    let audio = Audio::new();
    let bluetooth = Bluetooth::new();
    let content = ui::vbox(10);
    content.append(&audio.root);
    content.append(&Network::new(true).root);
    content.append(&bluetooth.root);
    let more = ui::action("All settings", {
        let app = app.clone();
        move || {
            // Both are installed in the same directory.
            let program = std::env::current_exe().unwrap_or_default();
            if let Err(error) = Command::new(program.with_file_name("settings")).spawn() {
                eprintln!("quick-panel: {error}");
            }
            app.quit();
        }
    });
    more.set_halign(gtk::Align::End);
    content.append(&more);
    let panel = ui::side_panel(&content, 380);

    // Do not lose a PIN prompt to a stray click; Escape still works.
    popups(app).open(&panel, move || !bluetooth.is_pairing());
    audio.focus();
    audio
}
