//! Keeps the memory of the apps small.

use std::time::Duration;

use gtk::glib;

unsafe extern "C" {
    safe fn malloc_trim(pad: usize) -> i32;
}

/// While the app runs. The C library keeps what it once had: building the
/// first window takes far more than the app needs later.
pub fn give_back() {
    glib::timeout_add_seconds_local_once(3, || {
        malloc_trim(0);
        glib::timeout_add_local(Duration::from_secs(20), || {
            malloc_trim(0);
            glib::ControlFlow::Continue
        });
    });
}

/// Call this first. GTK then draws without the graphics card: that takes less
/// than half the memory, and the first window does not wait for the driver.
pub fn draw_light() {
    if std::env::var_os("GSK_RENDERER").is_none() {
        // SAFETY: nothing else runs yet that could read the environment.
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }
}
