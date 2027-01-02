//! Ends processes.

use rustix::io::Errno;
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::models::process::Id;
use crate::services::sample::start_of;

/// The handle keeps the number from being reused between check and signal.
pub fn send(id: Id, signal: Signal) -> Result<(), Errno> {
    let Some(pid) = Pid::from_raw(id.pid) else {
        return Err(Errno::INVAL);
    };
    let handle = match pidfd_open(pid, PidfdFlags::empty()) {
        Err(Errno::SRCH) => return Ok(()),
        handle => handle?,
    };
    if !is_alive(id) {
        return Ok(());
    }
    match pidfd_send_signal(handle, signal) {
        Err(Errno::SRCH) => Ok(()),
        result => result,
    }
}

pub fn is_alive(id: Id) -> bool {
    start_of(id.pid) == Some(id.start)
}

#[cfg(test)]
mod tests;
