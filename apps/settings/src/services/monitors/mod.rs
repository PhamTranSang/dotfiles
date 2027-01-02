//! The monitors: how sway has them, and how it should have them.

use desktop::sway;
use serde_json::Value;

use crate::services::places::{self, Place};
use crate::services::store;

/// Width, height and thousandths of a hertz.
pub type Mode = (i32, i32, i32);

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: String,
    pub model: String,
    pub modes: Vec<Mode>,
    pub mode: Mode,
    pub scale: f64,
    pub turn: String,
    pub place: Place,
}

impl Output {
    /// In the units of the layout: after scale and rotation.
    fn size(&self) -> (i32, i32) {
        let scaled = |pixels: i32| (f64::from(pixels) / self.scale).round() as i32;
        let (width, height) = (scaled(self.mode.0), scaled(self.mode.1));
        match self.turn.ends_with("90") || self.turn.ends_with("270") {
            true => (height, width),
            false => (width, height),
        }
    }

    /// What follows "output NAME mode" in the config.
    fn values(&self) -> String {
        let (width, height, rate) = self.mode;
        // A virtual monitor has no rate.
        let rate = match rate {
            0 => String::new(),
            rate => format!("@{:.3}Hz", f64::from(rate) / 1000.0),
        };
        format!(
            "{width}x{height}{rate} position {} {} scale {} transform {}",
            self.place.x, self.place.y, self.scale, self.turn
        )
    }
}

pub fn read() -> Vec<Output> {
    parse(&sway::outputs())
}

/// Name and model of each one.
pub fn names() -> Vec<(String, String)> {
    let outputs = sway::outputs();
    let outputs = outputs.as_array().into_iter().flatten();
    outputs
        .filter(|output| output["active"] == true)
        .filter_map(|output| {
            let model = output["model"].as_str().unwrap_or_default();
            Some((output["name"].as_str()?.to_owned(), model.to_owned()))
        })
        .collect()
}

/// Moves one to where the user has let it go, or to the nearest place that works.
pub fn move_to(outputs: &mut [Output], index: usize, x: i32, y: i32) {
    let mut places: Vec<Place> = outputs.iter().map(|output| output.place).collect();
    let Some(&old) = places.get(index) else {
        return;
    };
    places[index] = places::snap(&places, index, Place { x, y, ..old });
    places::normalize(&mut places);
    for (output, place) in outputs.iter_mut().zip(places) {
        output.place = place;
    }
}

/// Changes one. The others make room when it gets another size.
pub fn change(outputs: &mut [Output], index: usize, change: impl FnOnce(&mut Output)) {
    let Some(output) = outputs.get_mut(index) else {
        return;
    };
    change(output);
    let (width, height) = output.size();
    let mut places: Vec<Place> = outputs.iter().map(|output| output.place).collect();
    if (places[index].width, places[index].height) != (width, height) {
        places::resize(&mut places, index, width, height);
        places::normalize(&mut places);
        for (output, place) in outputs.iter_mut().zip(places) {
            output.place = place;
        }
    }
}

/// Until the next start of sway, unless they are saved.
pub fn send(outputs: &[Output]) -> Result<(), String> {
    outputs.iter().try_for_each(|output| {
        sway::run(&format!("output {} mode {}", output.name, output.values()))
    })
}

pub fn save(outputs: &[Output]) -> Result<(), String> {
    outputs.iter().try_for_each(|output| {
        let key = format!("output {} mode", output.name);
        store::set(&key, Some(&output.values()))
    })
}

fn parse(outputs: &Value) -> Vec<Output> {
    let outputs = outputs.as_array().into_iter().flatten();
    outputs
        .filter(|output| output["active"] == true)
        .filter_map(|output| {
            let number = |value: &Value| value.as_i64().map(|number| number as i32);
            let mode = |mode: &Value| {
                Some((
                    number(&mode["width"])?,
                    number(&mode["height"])?,
                    number(&mode["refresh"])?,
                ))
            };
            let current = mode(&output["current_mode"])?;
            let mut modes: Vec<Mode> = output["modes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(mode)
                .collect();
            if !modes.contains(&current) {
                modes.push(current);
            }
            modes.sort_by_key(|&(width, height, rate)| {
                std::cmp::Reverse((width * height, width, rate))
            });
            modes.dedup();
            let rect = &output["rect"];
            let word = |key: &str| {
                let word = output[key].as_str().unwrap_or_default();
                if word == "Unknown" { "" } else { word }.to_owned()
            };
            Some(Output {
                name: output["name"].as_str()?.to_owned(),
                model: format!("{} {}", word("make"), word("model"))
                    .trim()
                    .to_owned(),
                modes,
                mode: current,
                scale: output["scale"].as_f64().filter(|scale| *scale > 0.0)?,
                turn: output["transform"].as_str().unwrap_or("normal").to_owned(),
                place: Place {
                    x: number(&rect["x"])?,
                    y: number(&rect["y"])?,
                    width: number(&rect["width"])?,
                    height: number(&rect["height"])?,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
