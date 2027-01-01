//! Questions and commands to sway, see sway-ipc(7).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

const MAGIC: &[u8] = b"i3-ipc";
const COMMAND: u32 = 0;
const GET_OUTPUTS: u32 = 3;
const GET_TREE: u32 = 4;
const GET_VERSION: u32 = 7;
const GET_INPUTS: u32 = 100;

fn ask(kind: u32, payload: &str) -> Option<Value> {
    let mut sway = UnixStream::connect(std::env::var_os("SWAYSOCK")?).ok()?;
    let timeout = Some(Duration::from_secs(1));
    sway.set_read_timeout(timeout).ok()?;
    sway.set_write_timeout(timeout).ok()?;
    let mut message = MAGIC.to_vec();
    message.extend((payload.len() as u32).to_ne_bytes());
    message.extend(kind.to_ne_bytes());
    message.extend(payload.as_bytes());
    sway.write_all(&message).ok()?;
    let mut head = [0; 14];
    sway.read_exact(&mut head).ok()?;
    let length = u32::from_ne_bytes(head[6..10].try_into().ok()?);
    let mut reply = vec![0; length as usize];
    sway.read_exact(&mut reply).ok()?;
    serde_json::from_slice(&reply).ok()
}

/// The app id, or the class of an X11 window, by process. Empty without sway.
pub fn windows() -> HashMap<i32, String> {
    let mut windows = HashMap::new();
    if let Some(tree) = ask(GET_TREE, "") {
        collect(&tree, &mut windows);
    }
    windows
}

fn collect(node: &Value, windows: &mut HashMap<i32, String>) {
    if let Some(pid) = node["pid"].as_i64() {
        let id = node["app_id"]
            .as_str()
            .or_else(|| node["window_properties"]["class"].as_str());
        windows.insert(pid as i32, id.unwrap_or_default().to_owned());
    }
    for children in ["nodes", "floating_nodes"] {
        for child in node[children].as_array().into_iter().flatten() {
            collect(child, windows);
        }
    }
}

/// Where the content of the window starts in the layout of the monitors.
pub fn origin(app_id: &str) -> Option<(i32, i32)> {
    origin_in(&ask(GET_TREE, "")?, app_id)
}

fn origin_in(node: &Value, app_id: &str) -> Option<(i32, i32)> {
    if node["app_id"] == app_id {
        let at = |key| {
            let inside = node["window_rect"][key].as_i64().unwrap_or(0);
            Some((node["rect"][key].as_i64()? + inside) as i32)
        };
        return Some((at("x")?, at("y")?));
    }
    ["nodes", "floating_nodes"]
        .iter()
        .flat_map(|children| node[children].as_array().into_iter().flatten())
        .find_map(|child| origin_in(child, app_id))
}

/// The file that sway has loaded.
pub fn config() -> Option<PathBuf> {
    let version = ask(GET_VERSION, "")?;
    version["loaded_config_file_name"].as_str().map(Into::into)
}

pub fn outputs() -> Value {
    ask(GET_OUTPUTS, "").unwrap_or_default()
}

pub fn inputs() -> Value {
    ask(GET_INPUTS, "").unwrap_or_default()
}

/// Runs a line as if it stood in the config.
pub fn run(command: &str) -> Result<(), String> {
    let reply = ask(COMMAND, command).ok_or("Sway does not answer")?;
    let failed = reply
        .as_array()
        .into_iter()
        .flatten()
        .find(|result| result["success"] == false);
    match failed {
        Some(result) => Err(result["error"].as_str().unwrap_or("Sway refused it").into()),
        None => Ok(()),
    }
}

/// Also leads to the workspace of the window.
pub fn focus(app_id: &str) {
    ask(COMMAND, &format!("[app_id=\"{app_id}\"] focus"));
}

#[cfg(test)]
mod tests {
    use super::origin_in;

    #[test]
    fn finds_where_a_window_starts() {
        let window = serde_json::json!({
            "app_id": "me",
            "rect": { "x": 320, "y": 1080 },
            "window_rect": { "x": 2, "y": 3 },
        });
        let tree = serde_json::json!({ "nodes": [
            { "app_id": null, "nodes": [] },
            { "floating_nodes": [window] },
        ] });
        assert_eq!(origin_in(&tree, "me"), Some((322, 1083)));
        assert_eq!(origin_in(&tree, "you"), None);
    }
}
