//! What is seen: each page puts components of `kit-ui` together, fills them from
//! `services`, and sends back what the user does.

pub mod audio;
pub mod bluetooth;
pub mod network;
pub mod sound;

use std::rc::Rc;

use kit_ui as ui;

use crate::services::pactl;

const SPEAKER: [&str; 2] = ["\u{f057e}", "\u{f0581}"];
const MICROPHONE: [&str; 2] = ["\u{f036c}", "\u{f036d}"];

/// The volume of `target`, of a kind that `pactl set-<kind>-volume` knows, such
/// as "sink".
fn volume(name: &str, icons: [&'static str; 2], kind: &'static str, target: &str) -> Rc<ui::Level> {
    let (muted, changed) = (target.to_owned(), target.to_owned());
    ui::Level::new(
        name,
        icons,
        move || pactl::toggle_mute(kind, &muted),
        move |volume| {
            let target = changed.clone();
            async move { pactl::set_volume(kind, &target, volume).await }
        },
    )
}
