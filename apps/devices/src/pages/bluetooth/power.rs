//! The switch: turns the adapter on and brings back the devices.

use std::rc::Rc;
use std::time::Duration;

use gtk::glib;

use super::Bluetooth;
use crate::services::bluez;
use crate::services::bus::Service;

const RETRY_DELAY: Duration = Duration::from_secs(2);

impl Bluetooth {
    pub(super) fn set_power(self: &Rc<Self>, on: bool) {
        self.with_adapter(move |this, bus, adapter| async move {
            let result = bluez::set_power(&bus, &adapter, on).await;
            this.update(|view| view.message = result.err());
            this.sync_switch(&this.view.borrow());
            let powered = on && this.view.borrow().message.is_none();
            if powered {
                this.reconnect(&bus).await;
            }
            this.refresh();
        });
    }

    /// Connects every paired device, all at once so that an absent one does
    /// not hold up the others.
    async fn reconnect(self: &Rc<Self>, bus: &Service) {
        let snapshot = bluez::snapshot(bus).await;
        let devices = snapshot.devices.iter();
        for device in devices.filter(|d| d.paired && !d.connected) {
            let (this, bus, path) = (self.clone(), bus.clone(), device.path.clone());
            glib::spawn_future_local(async move {
                this.update(|view| {
                    view.notes.insert(path.clone(), "Connecting…".to_owned());
                });
                if bluez::connect(&bus, &path).await.is_err() {
                    // The adapter may still be busy with another device.
                    glib::timeout_future(RETRY_DELAY).await;
                    let powered = this.view.borrow().bluez.powered;
                    if powered {
                        let _ = bluez::connect(&bus, &path).await;
                    }
                }
                // A device that is off or away is simply "Not connected".
                this.update(|view| {
                    view.notes.remove(&path);
                });
                this.refresh();
            });
        }
    }
}
