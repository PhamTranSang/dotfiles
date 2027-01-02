//! Turns bursts of change events into single updates.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;

#[derive(Default)]
pub struct Coalesce {
    running: Cell<bool>,
    again: Cell<bool>,
}

impl Coalesce {
    /// Runs `update` now, or once more after the current run if one is active.
    pub fn trigger(self: &Rc<Self>, update: impl AsyncFn() + 'static) {
        if self.running.replace(true) {
            self.again.set(true);
            return;
        }
        let this = self.clone();
        glib::spawn_future_local(async move {
            loop {
                this.again.set(false);
                update().await;
                glib::timeout_future(Duration::from_millis(80)).await;
                if !this.again.get() {
                    break;
                }
            }
            this.running.set(false);
        });
    }
}
