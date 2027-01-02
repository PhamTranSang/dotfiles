//! Looks for new devices.

use std::rc::Rc;
use std::time::Duration;

use gtk::glib;

use super::Bluetooth;
use crate::services::bluez;
use crate::services::bus::Service;

const SCAN_TIME: Duration = Duration::from_secs(15);

impl Bluetooth {
    pub(super) fn scan(self: &Rc<Self>) {
        self.with_adapter(|this, bus, adapter| async move {
            let error = bluez::start_scan(&bus, &adapter).await.err();
            let started = error.is_none();
            this.update(|view| {
                view.message = error;
                view.scanning = started;
                view.show_nearby |= started;
            });
            if started {
                glib::timeout_future(SCAN_TIME).await;
                this.stop_scan(&bus, &adapter).await;
            }
        });
    }

    pub(super) async fn stop_scan(self: &Rc<Self>, bus: &Service, adapter: &str) {
        if self.view.borrow().scanning {
            self.update(|view| view.scanning = false);
            bluez::stop_scan(bus, adapter).await;
        }
    }
}
