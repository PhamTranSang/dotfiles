//! Waybar module: one JSON line now and one after every Bluetooth change.

use std::cell::RefCell;
use std::io::Write;
use std::process::ExitCode;
use std::rc::Rc;

use gtk::glib;
use serde_json::json;

use devices::Coalesce;
use devices::bluez;
use devices::bus::Service;
use devices::models::bluetooth::Snapshot;

pub fn run() -> ExitCode {
    let Some(service) = Service::new(bluez::SERVICE) else {
        return ExitCode::FAILURE;
    };
    let main_loop = glib::MainLoop::new(None, false);
    let updates = Rc::new(Coalesce::default());
    let last = Rc::new(RefCell::new(String::new()));
    let update = {
        let (service, main_loop) = (service.clone(), main_loop.clone());
        move || {
            let (service, main_loop, last) = (service.clone(), main_loop.clone(), last.clone());
            updates.trigger(async move || {
                let line = line(&bluez::snapshot(&service).await);
                if line != *last.borrow() {
                    // Waybar is gone when its pipe is closed.
                    if writeln!(std::io::stdout(), "{line}").is_err() {
                        main_loop.quit();
                    }
                    last.replace(line);
                }
            });
        }
    };
    let _subscriptions = service.watch(update.clone());
    update();
    main_loop.run();
    ExitCode::SUCCESS
}

fn line(snapshot: &Snapshot) -> String {
    if !snapshot.running {
        return json!({ "text": "" }).to_string();
    }
    let paired: Vec<_> = snapshot.devices.iter().filter(|d| d.paired).collect();
    let (icon, class, mut tooltip) = match (&snapshot.adapter, snapshot.powered) {
        (None, _) => (
            "\u{f294}",
            "no-controller",
            "No Bluetooth adapter".to_owned(),
        ),
        (_, false) => ("\u{f00b2}", "off", "Bluetooth: Off".to_owned()),
        _ if paired.iter().any(|d| d.connected) => {
            ("\u{f294}", "connected", "Bluetooth: On".to_owned())
        }
        _ => ("\u{f294}", "disconnected", "Bluetooth: On".to_owned()),
    };
    if snapshot.powered {
        for device in &paired {
            let state = if device.connected {
                "Connected"
            } else {
                "Disconnected"
            };
            // Waybar reads tooltips as Pango markup.
            let name = glib::markup_escape_text(&device.name);
            tooltip += &format!("\n{name} — {state}");
            if let Some(battery) = device.battery {
                tooltip += &format!(" — {battery}%");
            }
        }
        if paired.is_empty() {
            tooltip += "\nNo paired devices";
        }
    }
    json!({ "text": icon, "tooltip": tooltip, "class": class }).to_string()
}
