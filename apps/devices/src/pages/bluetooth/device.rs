//! One device: its row, and to connect, rename or forget it.

use std::rc::Rc;

use gtk::prelude::{BoxExt, EditableExt, WidgetExt};
use kit_ui as ui;

use super::{Bluetooth, View};
use crate::models::bluetooth::Device;
use crate::services::bluez;

impl Bluetooth {
    pub(super) fn render_device(self: &Rc<Self>, view: &View, device: &Device) {
        let mut state = match view.notes.get(&device.path) {
            Some(note) => note.clone(),
            None if device.connected => "Connected".to_owned(),
            None if device.paired => "Not connected".to_owned(),
            None => "Ready to pair".to_owned(),
        };
        if let Some(battery) = device.battery {
            state += &format!(" · {battery}%");
        }
        let action = match (device.paired, device.connected) {
            (_, true) => "Disconnect",
            (true, false) => "Connect",
            (false, false) => "Pair",
        };
        let button = ui::action(action, {
            let (this, device) = (self.clone(), device.clone());
            move || {
                if device.paired || device.connected {
                    this.toggle(device.clone());
                } else {
                    this.pair(device.clone());
                }
            }
        });
        button.set_sensitive(view.busy.is_none());
        ui::describe(&button, &format!("{action} {}", device.name));
        let mut buttons = vec![button];
        if device.paired {
            let more = ui::action("\u{f01d9}", {
                let (this, device) = (self.clone(), device.clone());
                move || this.toggle_menu(&device)
            });
            more.set_tooltip_text(Some("Rename or forget"));
            ui::describe(&more, &format!("Rename or forget {}", device.name));
            more.set_sensitive(view.busy.is_none());
            buttons.push(more);
        }
        let icon = device_icon(&device.icon);
        let row = ui::item_row(icon, &device.name, &state, device.connected, &buttons);
        self.list.append(&row);
        self.form.place(&device.path, &self.list);
        if let Some(prompt) = &view.prompt
            && view.busy.as_ref() == Some(&device.path)
        {
            self.render_prompt(prompt);
        }
    }

    fn toggle(self: &Rc<Self>, device: Device) {
        self.with_adapter(move |this, bus, _| async move {
            let path = &device.path;
            let error = if device.connected {
                this.start(path, "Disconnecting…");
                let result = bluez::disconnect(&bus, path).await;
                result.err().map(|_| "Could not disconnect")
            } else {
                this.start(path, "Connecting…");
                let result = bluez::connect(&bus, path).await;
                result.err().map(|_| "Could not connect")
            };
            this.finish(path, error.map(str::to_owned));
        });
    }

    fn close_form(self: &Rc<Self>) {
        self.form.close();
        self.render();
    }

    fn toggle_menu(self: &Rc<Self>, device: &Device) {
        if self.form.is_open(&device.path) {
            self.close_form();
            return;
        }
        let rename = ui::action("Rename", {
            let (this, device) = (self.clone(), device.clone());
            move || this.ask_name(&device)
        });
        let forget = ui::action("Forget", {
            let (this, device) = (self.clone(), device.clone());
            move || this.ask_forget(&device)
        });
        let form = ui::form();
        form.append(&ui::buttons(&[&rename, &forget]));
        self.form.open(&device.path, &form);
        self.render();
    }

    fn ask_name(self: &Rc<Self>, device: &Device) {
        let entry = ui::entry("Name", "Empty: the original name");
        entry.set_text(&device.name);
        let (this, path) = (self.clone(), device.path.clone());
        let cancel = self.clone();
        let form = ui::ask(
            &entry,
            "Rename",
            move || cancel.close_form(),
            move |name| {
                let (path, name) = (path.clone(), name.trim().to_owned());
                this.form.close();
                this.with_adapter(move |this, bus, _| async move {
                    this.start(&path, "Renaming…");
                    let result = bluez::rename(&bus, &path, &name).await;
                    this.finish(&path, result.err());
                });
            },
        );
        self.form.open(&device.path, &form);
        self.render();
        entry.grab_focus();
    }

    fn ask_forget(self: &Rc<Self>, device: &Device) {
        let (this, path) = (self.clone(), device.path.clone());
        let cancel = self.clone();
        let form = ui::confirm(
            &format!(
                "Forget {}? You will have to pair it again to use it.",
                device.name
            ),
            "Forget",
            move || cancel.close_form(),
            move || {
                let path = path.clone();
                this.form.close();
                this.with_adapter(move |this, bus, adapter| async move {
                    this.start(&path, "Forgetting…");
                    let result = bluez::forget(&bus, &adapter, &path).await;
                    this.finish(&path, result.err());
                });
            },
        );
        self.form.open(&device.path, &form);
        self.render();
    }
}

fn device_icon(name: &str) -> &'static str {
    match name {
        "input-keyboard" => "\u{f030c}",
        "input-mouse" => "\u{f037d}",
        "input-gaming" => "\u{f0297}",
        "phone" => "\u{f011c}",
        "computer" => "\u{f0322}",
        _ if name.starts_with("audio") => "\u{f02cb}",
        _ => "\u{f294}",
    }
}
