//! Logs in through greetd, see greetd-ipc(7).

use std::io::{Error, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use serde_json::{Value, json};

/// What LightDM took from sway.desktop. logind reads the first two.
const ENVIRONMENT: [&str; 3] = [
    "XDG_SESSION_TYPE=wayland",
    "XDG_SESSION_DESKTOP=sway",
    "XDG_CURRENT_DESKTOP=sway:wlroots",
];

/// Schedules `session` for after the end of this process. Blocks, for some
/// seconds after a wrong password. The error is for the user.
pub fn log_in(user: &str, password: &str, session: &Path) -> Result<(), String> {
    let socket = std::env::var_os("GREETD_SOCK").ok_or("greetd did not start this screen")?;
    let mut greetd =
        UnixStream::connect(socket).map_err(|error| format!("Cannot reach greetd: {error}"))?;
    // greetd keeps a failed login until it is canceled.
    send(&mut greetd, &json!({ "type": "cancel_session" }))?;
    let result = authenticate(&mut greetd, user, password).and_then(|()| {
        let start = json!({ "type": "start_session", "cmd": [session], "env": ENVIRONMENT });
        let reply = send(&mut greetd, &start)?;
        match text(&reply, "type") {
            "success" => Ok(()),
            _ => Err(format!("Cannot start: {}", text(&reply, "description"))),
        }
    });
    if result.is_err() {
        // The next login cancels too, if this fails.
        let _ = send(&mut greetd, &json!({ "type": "cancel_session" }));
    }
    result
}

fn authenticate(greetd: &mut UnixStream, user: &str, password: &str) -> Result<(), String> {
    let mut password = Some(password);
    // What PAM had to say, such as "The account is locked".
    let mut messages = Vec::new();
    let mut reply = send(
        greetd,
        &json!({ "type": "create_session", "username": user }),
    )?;
    loop {
        let answer = match text(&reply, "type") {
            "success" => return Ok(()),
            "auth_message" => {
                let message = text(&reply, "auth_message");
                match text(&reply, "auth_message_type") {
                    "info" | "error" => {
                        messages.push(message.to_owned());
                        None
                    }
                    _ => Some(
                        password
                            .take()
                            .ok_or_else(|| format!("Cannot answer \u{201c}{message}\u{201d}"))?,
                    ),
                }
            }
            _ if !messages.is_empty() => return Err(messages.join("\n")),
            _ if text(&reply, "error_type") == "auth_error" => return Err("Wrong password".into()),
            _ => return Err(format!("Cannot log in: {}", text(&reply, "description"))),
        };
        let response = json!({ "type": "post_auth_message_response", "response": answer });
        reply = send(greetd, &response)?;
    }
}

fn text<'a>(reply: &'a Value, key: &str) -> &'a str {
    reply[key].as_str().unwrap_or_default()
}

/// Both ways: the length in native byte order, then JSON.
fn send(greetd: &mut UnixStream, request: &Value) -> Result<Value, String> {
    let lost = |error: Error| format!("Lost greetd: {error}");
    let request = request.to_string();
    let mut packet = (request.len() as u32).to_ne_bytes().to_vec();
    packet.extend(request.as_bytes());
    greetd.write_all(&packet).map_err(lost)?;
    let mut length = [0; 4];
    greetd.read_exact(&mut length).map_err(lost)?;
    let mut reply = vec![0; u32::from_ne_bytes(length) as usize];
    greetd.read_exact(&mut reply).map_err(lost)?;
    serde_json::from_slice(&reply).map_err(|error| format!("Cannot read greetd: {error}"))
}
