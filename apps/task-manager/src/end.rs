//! Ends processes.

use rustix::io::Errno;
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::sample::Id;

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
    crate::sample::start_of(id.pid) == Some(id.start)
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::{Id, Signal, send};

    #[test]
    fn ends_only_the_process_it_means() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let pid = child.id() as i32;
        let start = crate::sample::start_of(pid).unwrap();
        let other = Id {
            pid,
            start: start + 1,
        };
        send(other, Signal::KILL).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        send(Id { pid, start }, Signal::TERM).unwrap();
        assert!(!child.wait().unwrap().success());
        send(Id { pid, start }, Signal::TERM).unwrap();
    }
}
