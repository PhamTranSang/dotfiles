use std::process::Command;

use super::{Id, Signal, send, start_of};

#[test]
fn ends_only_the_process_it_means() {
    let mut child = Command::new("sleep").arg("60").spawn().unwrap();
    let pid = child.id() as i32;
    let start = start_of(pid).unwrap();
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
