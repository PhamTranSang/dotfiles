//! Mouse pointers: the installed ones, and copies of them in another color.
//!
//! They are files of libXcursor, see Xcursor(3): a table of contents, and then
//! images with one 32-bit pixel after the other.

use std::fs;
use std::path::{Path, PathBuf};

use gtk::prelude::{Cast, SettingsExt};
use gtk::{gdk, gio, glib};
use kit::sway;

use crate::store;

const KEY: &str = "seat * xcursor_theme";
/// Before the name of a copy, and the color: `Colored-f0a040-Adwaita`.
const COPY: &str = "Colored-";
const IMAGE: u32 = 0xfffd_0002;
const PIXELS: usize = 36;

#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    pub theme: String,
    /// `#rrggbb`, or `None` for the colors it came with.
    pub color: Option<String>,
    pub size: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
}

impl Cursor {
    pub fn current() -> Self {
        let value = store::get(KEY).unwrap_or_default();
        let (name, size) = value.rsplit_once(' ').unwrap_or((&value, ""));
        let name = name.trim_matches('"');
        let (theme, color) = match parts(name) {
            Some((color, theme)) => (theme, Some(format!("#{color}"))),
            None => (name, None),
        };
        Cursor {
            theme: if theme.is_empty() { "Adwaita" } else { theme }.into(),
            color,
            size: size.parse().unwrap_or(24),
        }
    }

    /// Also makes the copy.
    pub fn set(&self) -> Result<(), String> {
        let id = self.make()?;
        let value = format!("\"{id}\" {}", self.size);
        sway::run(&format!("{KEY} {value}"))?;
        store::set(KEY, Some(&value))?;
        self.tell(&id);
        remove_copies(&id);
        Ok(())
    }

    /// GTK and Firefox ask here instead of sway.
    fn tell(&self, id: &str) {
        if let Some(settings) = interface() {
            let _ = settings.set_string("cursor-theme", id);
            let _ = settings.set_int("cursor-size", self.size as i32);
            gio::Settings::sync();
        }
    }

    fn make(&self) -> Result<String, String> {
        let Some(color) = &self.color else {
            return Ok(self.theme.clone());
        };
        let themes = themes();
        let theme = themes.iter().find(|theme| theme.id == self.theme);
        let theme = theme.ok_or("This pointer is not installed any more")?;
        let id = format!("{COPY}{}-{}", color.trim_start_matches('#'), theme.id);
        let target = icons().join(&id);
        if !target.is_dir() {
            // Complete or not at all.
            let new = icons().join(format!("{id}.new"));
            let made = copy(theme, &new, color).and_then(|()| fs::rename(&new, &target));
            made.map_err(|error| format!("Cannot color the pointer: {error}"))?;
        }
        Ok(id)
    }
}

/// On a new machine the settings are there, but not the copy.
pub fn restore() -> Result<(), String> {
    if store::get(KEY).is_none() {
        return Ok(());
    }
    let cursor = Cursor::current();
    let id = cursor.make()?;
    cursor.tell(&id);
    Ok(())
}

pub fn interface() -> Option<gio::Settings> {
    const SCHEMA: &str = "org.gnome.desktop.interface";
    // Without the schema, GIO would end the program.
    gio::SettingsSchemaSource::default()?.lookup(SCHEMA, true)?;
    Some(gio::Settings::new(SCHEMA))
}

/// Color and theme of a copy.
fn parts(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(COPY)?.split_once('-')
}

fn icons() -> PathBuf {
    glib::user_data_dir().join("icons")
}

pub fn themes() -> Vec<Theme> {
    let mut places = vec![icons(), glib::home_dir().join(".icons")];
    places.extend(
        glib::system_data_dirs()
            .iter()
            .map(|data| data.join("icons")),
    );
    let mut themes: Vec<Theme> = Vec::new();
    for entry in places.iter().flat_map(fs::read_dir).flatten().flatten() {
        let path = entry.path();
        let id = entry.file_name().to_string_lossy().into_owned();
        // Sway would read a quote in another way.
        let usable = parts(&id).is_none() && !id.contains(['"', '\\', '$']);
        let known = themes.iter().any(|theme| theme.id == id);
        if usable && !known && path.join("cursors/left_ptr").is_file() {
            let index = fs::read_to_string(path.join("index.theme")).unwrap_or_default();
            let name = index.lines().find_map(|line| line.strip_prefix("Name="));
            themes.push(Theme {
                name: name.unwrap_or(&id).trim().to_owned(),
                id,
                path,
            });
        }
    }
    themes.sort_by_key(|theme| theme.name.to_lowercase());
    themes
}

/// What the theme looks like, in this color.
pub fn preview(theme: &Theme, color: Option<&str>, size: u32) -> Option<gdk::Texture> {
    let mut file = fs::read(theme.path.join("cursors/left_ptr")).ok()?;
    if let Some(color) = color {
        Tint::new(&file, color)?.apply(&mut file);
    }
    let images = images(&file);
    let image = images
        .iter()
        .min_by_key(|image| image.size.abs_diff(size))?;
    let pixels = glib::Bytes::from(&file[image.pixels()]);
    let (width, height) = (image.width as i32, image.height as i32);
    let format = gdk::MemoryFormat::B8g8r8a8Premultiplied;
    let stride = 4 * image.width;
    Some(gdk::MemoryTexture::new(width, height, format, &pixels, stride).upcast())
}

fn copy(theme: &Theme, target: &Path, color: &str) -> std::io::Result<()> {
    let _ = fs::remove_dir_all(target);
    let (from, to) = (theme.path.join("cursors"), target.join("cursors"));
    fs::create_dir_all(&to)?;
    let arrow = fs::read(from.join("left_ptr"))?;
    let tint = Tint::new(&arrow, color)
        .ok_or_else(|| std::io::Error::other("its files have another format"))?;
    for entry in from.read_dir()? {
        let (path, to) = (entry?.path(), &to);
        let to = to.join(path.file_name().unwrap_or_default());
        // Most names are links to another one.
        match fs::read_link(&path) {
            Ok(link) if link.components().count() == 1 => std::os::unix::fs::symlink(link, to)?,
            _ if path.is_file() => {
                let mut file = fs::read(&path)?;
                tint.apply(&mut file);
                fs::write(to, file)?;
            }
            _ => {}
        }
    }
    fs::write(
        target.join("index.theme"),
        format!(
            "[Icon Theme]\nName={} {color}\nComment=Made by the app Settings\nInherits={}\n",
            theme.name, theme.id
        ),
    )
}

/// Only what this app made.
fn remove_copies(keep: &str) {
    for entry in icons().read_dir().into_iter().flatten().flatten() {
        let name = entry.file_name();
        let old = name
            .to_str()
            .is_some_and(|name| name != keep && parts(name).is_some());
        let index = fs::read_to_string(entry.path().join("index.theme")).unwrap_or_default();
        if old && index.contains("\nComment=Made by the app Settings\n") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

struct Image {
    size: u32,
    width: usize,
    height: usize,
    start: usize,
}

impl Image {
    fn pixels(&self) -> std::ops::Range<usize> {
        let start = self.start + PIXELS;
        start..start + 4 * self.width * self.height
    }
}

fn number(file: &[u8], at: usize) -> Option<u32> {
    let bytes = file.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// Those that lie within the file.
fn images(file: &[u8]) -> Vec<Image> {
    if !file.starts_with(b"Xcur") {
        return Vec::new();
    }
    let (head, count) = (number(file, 4).unwrap_or(0), number(file, 12).unwrap_or(0));
    let entries = (0..count as usize).map_while(|index| {
        let entry = head as usize + 12 * index;
        Some((number(file, entry)?, number(file, entry + 8)? as usize))
    });
    let image = |start: usize| {
        let image = Image {
            size: number(file, start + 8)?,
            width: number(file, start + 16)? as usize,
            height: number(file, start + 20)? as usize,
            start,
        };
        // The largest that libXcursor takes.
        let fits = image.width <= 0x7fff && image.height <= 0x7fff;
        (fits && image.pixels().end <= file.len()).then_some(image)
    };
    entries
        .filter(|(kind, _)| *kind == IMAGE)
        .filter_map(|(_, start)| image(start))
        .collect()
}

/// A pointer has a body and an outline, one dark and one light. The body gets
/// the color, and the outline what stands out from it.
struct Tint {
    body: [f32; 3],
    outline: [f32; 3],
    /// The brightness of both, in the original.
    from: f32,
    to: f32,
}

/// Blue, green and red without the opacity, and the opacity.
fn split(pixel: &[u8]) -> ([f32; 3], f32) {
    let alpha = f32::from(pixel[3]) / 255.0;
    let part = |part: u8| (f32::from(part) / 255.0 / alpha.max(0.001)).min(1.0);
    ([part(pixel[0]), part(pixel[1]), part(pixel[2])], alpha)
}

fn brightness([blue, green, red]: [f32; 3]) -> f32 {
    0.299 * red + 0.587 * green + 0.114 * blue
}

/// Signs beside the arrow, such as a green plus, keep their color.
fn is_grey(color: [f32; 3]) -> bool {
    let most = color.iter().copied().fold(0.0, f32::max);
    let least = color.iter().copied().fold(1.0, f32::min);
    most - least < 0.25
}

impl Tint {
    fn new(arrow: &[u8], color: &str) -> Option<Self> {
        let color = gdk::RGBA::parse(color).ok()?;
        let images = images(arrow);
        let image = images.iter().max_by_key(|image| image.size)?;
        let (mut dark, mut light) = (Vec::new(), Vec::new());
        for pixel in arrow[image.pixels()].as_chunks::<4>().0 {
            let (color, alpha) = split(pixel);
            let value = brightness(color);
            if alpha > 0.9 {
                if value < 0.5 { &mut dark } else { &mut light }.push(value);
            }
        }
        let middle = |values: &mut Vec<f32>, without: f32| {
            values.sort_by(f32::total_cmp);
            values.get(values.len() / 2).copied().unwrap_or(without)
        };
        let is_dark = dark.len() > light.len();
        let (dark, light) = (middle(&mut dark, 0.0), middle(&mut light, 1.0));
        let (from, to) = if is_dark {
            (dark, light)
        } else {
            (light, dark)
        };
        let body = [color.blue(), color.green(), color.red()];
        let outline = if brightness(body) > 0.5 { 0.08 } else { 1.0 };
        Some(Tint {
            body,
            outline: [outline; 3],
            from,
            to,
        })
    }

    fn apply(&self, file: &mut [u8]) {
        for image in images(file) {
            for pixel in file[image.pixels()].as_chunks_mut::<4>().0 {
                let (color, alpha) = split(pixel);
                let value = brightness(color);
                // The shadow is dark and faint, whatever the body is.
                let shadow = alpha < 0.6 && value < 0.35 && self.from < self.to;
                if alpha == 0.0 || shadow || !is_grey(color) {
                    continue;
                }
                let part = ((value - self.from) / (self.to - self.from)).clamp(0.0, 1.0);
                for (byte, (body, outline)) in
                    pixel.iter_mut().zip(self.body.iter().zip(self.outline))
                {
                    *byte = ((body + (outline - body) * part) * alpha * 255.0).round() as u8;
                }
            }
        }
    }
}

/// The dark mode of apps that ask for it, such as Firefox.
pub fn set_dark(dark: bool) -> Result<(), String> {
    let value = if dark { "prefer-dark" } else { "default" };
    let settings = interface().ok_or("The settings of GTK are not installed")?;
    settings
        .set_string("color-scheme", value)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{IMAGE, Tint, images, parts};

    /// One image of 2 x 2: dark body, body, light outline, green.
    fn file() -> Vec<u8> {
        let mut file = b"Xcur".to_vec();
        for number in [
            16, 0x1_0000, 1, IMAGE, 24, 28, 36, IMAGE, 24, 1, 2, 2, 0, 0, 0,
        ] {
            file.extend(u32::to_le_bytes(number));
        }
        file.extend([
            0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255, 0, 200, 0, 255,
        ]);
        file
    }

    #[test]
    fn colors_body_and_outline() {
        let mut file = file();
        Tint::new(&file, "#f0a040").unwrap().apply(&mut file);
        let pixels = &file[images(&file)[0].pixels()];
        assert_eq!(pixels[0..4], [0x40, 0xa0, 0xf0, 255]);
        assert_eq!(pixels[8..12], [20, 20, 20, 255]);
        assert_eq!(pixels[12..16], [0, 200, 0, 255]);
    }

    #[test]
    fn survives_a_broken_file() {
        assert!(images(b"Xcur").is_empty());
        assert!(images(b"PNG").is_empty());
        let file = file();
        for end in 0..file.len() {
            assert!(images(&file[..end]).is_empty());
        }
    }

    #[test]
    fn reads_the_name_of_a_copy() {
        assert_eq!(
            parts("Colored-f0a040-Breeze-Light"),
            Some(("f0a040", "Breeze-Light"))
        );
        assert_eq!(parts("Adwaita"), None);
    }
}
