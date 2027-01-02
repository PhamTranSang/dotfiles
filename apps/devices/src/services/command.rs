//! Runs other programs and reads their output.

use std::ffi::OsStr;

use gtk::gio;

pub fn spawn(command: &[&str]) -> Option<gio::Subprocess> {
    let launcher = gio::SubprocessLauncher::new(
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE,
    );
    launcher.setenv("LC_ALL", "C.UTF-8", true);
    let command: Vec<&OsStr> = command.iter().map(OsStr::new).collect();
    launcher
        .spawn(&command)
        .inspect_err(|error| eprintln!("devices: {error}"))
        .ok()
}

/// Runs a command and returns its output if it succeeded.
pub fn run(command: &[&str]) -> impl Future<Output = Option<String>> + 'static {
    let process = spawn(command);
    async move {
        let process = process?;
        let (stdout, _) = process.communicate_utf8_future(None).await.ok()?;
        process
            .is_successful()
            .then(|| stdout.map(String::from).unwrap_or_default())
    }
}
