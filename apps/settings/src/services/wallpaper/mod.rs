//! The picture of each monitor.
//!
//! Without one in the settings, `scripts/sway-auto-wallpaper` picks it.

use std::path::{Path, PathBuf};

use desktop::sway;
use devices::run;
use gtk::glib;

use crate::services::store;

/// `None` when it is chosen automatically.
pub fn current(output: &str) -> Option<PathBuf> {
    store::get(&key(output)).and_then(|value| path_of(&value))
}

/// Without a picture it is chosen automatically.
pub fn set(output: &str, picture: Option<&Path>) -> Result<(), String> {
    let Some(picture) = picture else {
        store::set(&key(output), None)?;
        let script = store::directory().join("scripts/sway-auto-wallpaper");
        let script = script.to_string_lossy().into_owned();
        glib::spawn_future_local(async move { run(&[&script]).await });
        return Ok(());
    };
    let value = value_of(picture)?;
    sway::run(&format!("{} {value}", key(output)))?;
    store::set(&key(output), Some(&value))
}

fn key(output: &str) -> String {
    format!("output {output} bg")
}

/// Sway expands what stands in the config, like a shell.
fn value_of(picture: &Path) -> Result<String, String> {
    let path = picture.to_str().unwrap_or("\n");
    if path.contains(['"', '\'', '\\', '$', '`', '*', '?', '[', ';', '\n']) {
        return Err(
            "Rename the picture first: its name or folder has signs that Sway cannot read".into(),
        );
    }
    Ok(format!("\"{path}\" fill"))
}

fn path_of(value: &str) -> Option<PathBuf> {
    let (path, _) = value.strip_prefix('"')?.split_once('"')?;
    Some(path.into())
}

/// Those that come with the desktop.
pub fn pictures() -> Vec<PathBuf> {
    let directory = store::directory().join("backgrounds");
    let files = directory.read_dir().into_iter().flatten().flatten();
    let mut pictures: Vec<PathBuf> = files
        .map(|file| file.path())
        .filter(|path| {
            let kind = path.extension().and_then(|kind| kind.to_str());
            kind.is_some_and(|kind| {
                ["png", "jpg", "jpeg", "webp"].contains(&kind.to_lowercase().as_str())
            })
        })
        .collect();
    pictures.sort();
    pictures
}

#[cfg(test)]
mod tests;
