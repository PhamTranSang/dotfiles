//! The themes, and the files that carry their colors to everything on the
//! desktop: `colors.css` for the apps, waybar and wofi, and one for each of mako,
//! alacritty, tmux and nvim.

use gtk::{gdk, glib};
use kit::{sway, theme};

use crate::store;

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    /// In the order of `NAMES`.
    colors: [u32; 15],
    /// Of the terminal: ground, text, the 8 colors, and the same brighter.
    terminal: [u32; 18],
}

const NAMES: [&str; 15] = [
    "ground", "list", "raised", "hover", "chosen", "line", "text", "quiet", "accent", "warning",
    "danger", "blue", "green", "purple", "teal",
];

macro_rules! theme {
    ($id:literal, $name:literal, $($color:literal)*; $($terminal:literal)*) => {
        Theme {
            id: $id,
            name: $name,
            colors: [$($color),*],
            terminal: [$($terminal),*],
        }
    };
}

/// The colors that their makers published, arranged like in the file manager Maia.
#[rustfmt::skip]
pub static THEMES: [Theme; 12] = [
    theme!("graphite", "Graphite",
        0x191919 0x252526 0x2f2f31 0x333336 0x3a3d41 0x343436 0xe8e8e8 0xa0a0a4
        0xf0a040 0xf2d15c 0xff6b6b 0x7fb7e6 0xa9c97c 0xc79bec 0x6fc7b8;
        0x1e1e1e 0xcccccc
        0x000000 0xcd3131 0x0dbc79 0xe5e510 0x2472c8 0xbc3fbc 0x11a8cd 0xe5e5e5
        0x666666 0xf14c4c 0x23d18b 0xf5f543 0x3b8eea 0xd670d6 0x29b8db 0xe5e5e5),
    theme!("tokyo-night", "Tokyo Night",
        0x16161e 0x1a1b26 0x24283b 0x292e42 0x32395a 0x292e42 0xc0caf5 0x8a90b0
        0x7aa2f7 0xe0af68 0xf7768e 0x7aa2f7 0x9ece6a 0xbb9af7 0x73daca;
        0x1a1b26 0xc0caf5
        0x15161e 0xf7768e 0x9ece6a 0xe0af68 0x7aa2f7 0xbb9af7 0x7dcfff 0xa9b1d6
        0x565f89 0xf7768e 0x9ece6a 0xe0af68 0x7aa2f7 0xbb9af7 0x7dcfff 0xc0caf5),
    theme!("catppuccin", "Catppuccin Mocha",
        0x181825 0x1e1e2e 0x29293c 0x313244 0x3e3f56 0x313244 0xcdd6f4 0x9399b2
        0xcba6f7 0xf9e2af 0xf38ba8 0x89b4fa 0xa6e3a1 0xcba6f7 0x94e2d5;
        0x1e1e2e 0xcdd6f4
        0x45475a 0xf38ba8 0xa6e3a1 0xf9e2af 0x89b4fa 0xf5c2e7 0x94e2d5 0xbac2de
        0x6c7086 0xf38ba8 0xa6e3a1 0xf9e2af 0x89b4fa 0xf5c2e7 0x94e2d5 0xa6adc8),
    theme!("gruvbox", "Gruvbox",
        0x1d2021 0x282828 0x32302f 0x3c3836 0x504945 0x3c3836 0xebdbb2 0xa89984
        0xd79921 0xfabd2f 0xfb4934 0x83a598 0xb8bb26 0xd3869b 0x8ec07c;
        0x282828 0xebdbb2
        0x282828 0xcc241d 0x98971a 0xd79921 0x458588 0xb16286 0x689d6a 0xa89984
        0x928374 0xfb4934 0xb8bb26 0xfabd2f 0x83a598 0xd3869b 0x8ec07c 0xebdbb2),
    theme!("dracula", "Dracula",
        0x21222c 0x282a36 0x343746 0x3a3d4e 0x44475a 0x343746 0xf8f8f2 0x9ea2bd
        0xbd93f9 0xf1fa8c 0xff5555 0x8be9fd 0x50fa7b 0xff79c6 0xffb86c;
        0x282a36 0xf8f8f2
        0x21222c 0xff5555 0x50fa7b 0xf1fa8c 0xbd93f9 0xff79c6 0x8be9fd 0xf8f8f2
        0x6272a4 0xff6e6e 0x69ff94 0xffffa5 0xd6acff 0xff92df 0xa4ffff 0xffffff),
    theme!("nord", "Nord",
        0x292e39 0x2e3440 0x3b4252 0x3f475a 0x4c566a 0x3b4252 0xeceff4 0xa3acbe
        0x88c0d0 0xebcb8b 0xe07a84 0x81a1c1 0xa3be8c 0xb48ead 0x8fbcbb;
        0x2e3440 0xd8dee9
        0x3b4252 0xbf616a 0xa3be8c 0xebcb8b 0x81a1c1 0xb48ead 0x88c0d0 0xe5e9f0
        0x616e88 0xbf616a 0xa3be8c 0xebcb8b 0x81a1c1 0xb48ead 0x8fbcbb 0xeceff4),
    theme!("one-dark", "One Dark",
        0x21252b 0x282c34 0x30353f 0x373c47 0x434a58 0x3a3f4b 0xd7dae0 0x9299a5
        0x61afef 0xe5c07b 0xe06c75 0x61afef 0x98c379 0xc678dd 0x56b6c2;
        0x282c34 0xabb2bf
        0x282c34 0xe06c75 0x98c379 0xe5c07b 0x61afef 0xc678dd 0x56b6c2 0xabb2bf
        0x5c6370 0xe06c75 0x98c379 0xe5c07b 0x61afef 0xc678dd 0x56b6c2 0xffffff),
    theme!("everforest", "Everforest",
        0x232a2e 0x2d353b 0x343f44 0x3d484d 0x475258 0x3d484d 0xd3c6aa 0x9da9a0
        0xa7c080 0xdbbc7f 0xe67e80 0x7fbbb3 0xa7c080 0xd699b6 0x83c092;
        0x2d353b 0xd3c6aa
        0x475258 0xe67e80 0xa7c080 0xdbbc7f 0x7fbbb3 0xd699b6 0x83c092 0xd3c6aa
        0x859289 0xe67e80 0xa7c080 0xdbbc7f 0x7fbbb3 0xd699b6 0x83c092 0xd3c6aa),
    theme!("rose-pine", "Ros\u{e9} Pine",
        0x16141f 0x1f1d2e 0x2a273f 0x322f48 0x403d52 0x2e2b42 0xe0def4 0x908caa
        0xebbcba 0xf6c177 0xeb6f92 0x9ccfd8 0x95b1ac 0xc4a7e7 0x3e8fb0;
        0x191724 0xe0def4
        0x26233a 0xeb6f92 0x31748f 0xf6c177 0x9ccfd8 0xc4a7e7 0xebbcba 0xe0def4
        0x6e6a86 0xeb6f92 0x31748f 0xf6c177 0x9ccfd8 0xc4a7e7 0xebbcba 0xe0def4),
    theme!("day", "Day",
        0xe9e9ec 0xffffff 0xf1f1f3 0xeaeaed 0xdcdce1 0xdedee2 0x18181b 0x62626a
        0x2067c9 0x9a6a00 0xc02b2b 0x2067c9 0x37761d 0x7a2eb8 0x0b6e8a;
        0xffffff 0x18181b
        0x18181b 0xc02b2b 0x37761d 0x9a6a00 0x2067c9 0x7a2eb8 0x0b6e8a 0x62626a
        0x6f757e 0xc02b2b 0x37761d 0x9a6a00 0x2067c9 0x7a2eb8 0x0b6e8a 0x18181b),
    theme!("latte", "Catppuccin Latte",
        0xdce0e8 0xeff1f5 0xe3e6ec 0xdce0e8 0xccd0da 0xccd0da 0x4c4f69 0x6c6f85
        0x8839ef 0xb67417 0xd20f39 0x1e66f5 0x3c9628 0x8839ef 0x179299;
        0xeff1f5 0x4c4f69
        0x5c5f77 0xd20f39 0x40a02b 0xdf8e1d 0x1e66f5 0xea76cb 0x179299 0xacb0be
        0x8c8fa1 0xd20f39 0x40a02b 0xdf8e1d 0x1e66f5 0xea76cb 0x179299 0xbcc0cc),
    theme!("solarized-light", "Solarized Light",
        0xe6dfca 0xfdf6e3 0xf1ead6 0xeae3cf 0xddd6c1 0xddd6c1 0x073642 0x586e75
        0x2080c0 0x8f6c00 0xdc322f 0x268bd2 0x6f7f00 0x6c71c4 0x2aa198;
        0xfdf6e3 0x657b83
        0x073642 0xdc322f 0x859900 0xb58900 0x268bd2 0xd33682 0x2aa198 0xeee8d5
        0x93a1a1 0xcb4b16 0x859900 0xb58900 0x268bd2 0x6c71c4 0x2aa198 0xfdf6e3),
];

const THEME: &str = "set $theme";
const ACCENT: &str = "set $accent";
const BORDER: &str = "client.focused";
/// Those of sway, see sway(5).
const NORMAL_BORDER: &str = "#4c7899 #285577 #ffffff #2e9ef4 #285577";

impl Theme {
    pub fn color(&self, name: &str) -> String {
        let index = NAMES.iter().position(|known| *known == name);
        format!("#{:06x}", self.colors[index.expect("a known color")])
    }

    fn terminal(&self) -> Vec<String> {
        let colors = self.terminal.iter();
        colors.map(|color| format!("#{color:06x}")).collect()
    }

    fn faint(&self) -> String {
        mix(&self.color("quiet"), &self.color("list"), 0.45)
    }
}

pub fn current() -> &'static Theme {
    let id = store::get(THEME).unwrap_or_default();
    let theme = THEMES.iter().find(|theme| theme.id == id);
    theme.unwrap_or(&THEMES[0])
}

/// `None` for that of the theme.
pub fn accent() -> Option<String> {
    store::get(ACCENT).filter(|color| gdk::RGBA::parse(color).is_ok())
}

pub fn has_border() -> bool {
    store::get(BORDER).is_some()
}

pub fn set_theme(theme: &Theme) -> Result<(), String> {
    store::set(THEME, Some(theme.id))?;
    apply()
}

pub fn set_accent(accent: Option<&str>) -> Result<(), String> {
    store::set(ACCENT, accent)?;
    apply()
}

pub fn set_border(on: bool) -> Result<(), String> {
    let value = on.then(border);
    sway::run(&format!(
        "{BORDER} {}",
        value.as_deref().unwrap_or(NORMAL_BORDER)
    ))?;
    store::set(BORDER, value.as_deref())
}

fn border() -> String {
    let theme = current();
    let accent = accent().unwrap_or_else(|| theme.color("accent"));
    let on_accent = readable_on(&accent);
    format!("{accent} {accent} {on_accent} {accent} {accent}")
}

/// Only the files.
pub fn write() -> Result<(), String> {
    let (theme, accent) = (current(), accent());
    store::write_file("colors.css", &css(theme, accent.as_deref()))?;
    store::write_file("colors.mako", &mako(theme, accent.as_deref()))?;
    store::write_file("colors.toml", &alacritty(theme))?;
    store::write_file("colors.tmux", &tmux(theme))?;
    store::write_file("colors.lua", &nvim(theme))
}

/// Also tells the programs that do not watch them.
fn apply() -> Result<(), String> {
    write()?;
    let tmux = store::directory().join("colors.tmux");
    let tmux = tmux.to_string_lossy().into_owned();
    // Without a tmux that runs, this does nothing.
    glib::spawn_future_local(devices::run(&["tmux", "source-file", &tmux]));
    glib::spawn_future_local(devices::run(&["makoctl", "reload"]));
    if has_border() {
        set_border(true)?;
    }
    Ok(())
}

fn css(theme: &Theme, accent: Option<&str>) -> String {
    let mut css = format!(
        "/* {}. Written by the app Settings, for the apps, waybar and wofi. */\n",
        theme.name
    );
    let mut add = |name: &str, color: &str| css += &format!("@define-color {name} {color};\n");
    for name in NAMES {
        match accent.filter(|_| name == "accent") {
            Some(accent) => add(name, accent),
            None => add(name, &theme.color(name)),
        }
    }
    let accent = accent.map_or_else(|| theme.color("accent"), Into::into);
    add("on_accent", readable_on(&accent));
    add("faint", &theme.faint());
    css
}

fn mako(theme: &Theme, accent: Option<&str>) -> String {
    let accent = accent.map_or_else(|| theme.color("accent"), Into::into);
    format!(
        "# {}. Written by the app Settings, for mako/config.\n\
         background-color={}\ntext-color={}\nborder-color={}\nprogress-color=over {accent}40\n",
        theme.name,
        theme.color("ground"),
        theme.color("text"),
        theme.color("chosen"),
    )
}

const TERMINAL: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

fn alacritty(theme: &Theme) -> String {
    let colors = theme.terminal();
    let mut toml = format!(
        "# {}. Written by the app Settings, for alacritty/alacritty.toml.\n\
         [colors.primary]\nbackground = \"{}\"\nforeground = \"{}\"\n",
        theme.name, colors[0], colors[1]
    );
    for (group, colors) in [("normal", &colors[2..10]), ("bright", &colors[10..])] {
        toml += &format!("\n[colors.{group}]\n");
        for (name, color) in TERMINAL.iter().zip(colors) {
            toml += &format!("{name} = \"{color}\"\n");
        }
    }
    toml
}

/// The ground is that of the terminal.
fn tmux(theme: &Theme) -> String {
    let (other, current) = match theme.id {
        "graphite" => ("#6b6b6b".into(), "#ffffff".into()),
        _ => (theme.color("quiet"), theme.color("text")),
    };
    format!(
        "# {}. Written by the app Settings, for tmux/tmux.conf.\n\
         set -g window-status-style \"fg={other},bg=default\"\n\
         set -g window-status-current-style \"fg={current},bg=default,bold\"\n",
        theme.name
    )
}

fn nvim(theme: &Theme) -> String {
    let mut lua = format!(
        "-- {}. Written by the app Settings, for nvim/lua/theme.lua.\nreturn {{\n",
        theme.name
    );
    let mut add = |name: &str, color: &str| lua += &format!("  {name} = \"{color}\",\n");
    add("id", theme.id);
    for name in NAMES {
        add(name, &theme.color(name));
    }
    let terminal = theme.terminal();
    add("editor", &terminal[0]);
    add("editor_text", &terminal[1]);
    let terminal = terminal[2..].join("\", \"");
    lua + &format!("  terminal = {{ \"{terminal}\" }},\n}}\n")
}

/// Near black or white, whichever stands out more.
pub fn readable_on(color: &str) -> &'static str {
    let color = gdk::RGBA::parse(color).unwrap_or(gdk::RGBA::BLACK);
    if theme::brightness(&color) > 0.5 {
        "#1b1206"
    } else {
        "#ffffff"
    }
}

fn mix(from: &str, to: &str, part: f32) -> String {
    let parse = |color: &str| gdk::RGBA::parse(color).unwrap_or(gdk::RGBA::BLACK);
    let (from, to) = (parse(from), parse(to));
    let mix = |from: f32, to: f32| from + (to - from) * part;
    hex(&gdk::RGBA::new(
        mix(from.red(), to.red()),
        mix(from.green(), to.green()),
        mix(from.blue(), to.blue()),
        1.0,
    ))
}

pub fn hex(color: &gdk::RGBA) -> String {
    let byte = |part: f32| (part * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.red()),
        byte(color.green()),
        byte(color.blue())
    )
}

#[cfg(test)]
mod tests {
    use gtk::gdk;
    use kit::theme;

    use super::{NAMES, THEMES, css};

    #[test]
    fn writes_all_colors() {
        for name in ["on_accent", "faint"].iter().chain(&NAMES) {
            let css = css(&THEMES[0], None);
            assert!(theme::value(&css, name).is_some(), "{name}");
            assert!(theme::value(theme::COLORS, name).is_some(), "{name}");
        }
        let css = css(&THEMES[0], Some("#1793d1"));
        assert_eq!(theme::value(&css, "accent"), Some("#1793d1"));
        assert_eq!(theme::value(&css, "on_accent"), Some("#ffffff"));
    }

    #[test]
    fn text_is_readable() {
        let light = |color: &str| {
            let color = gdk::RGBA::parse(color).unwrap();
            let part = |part: f32| match part {
                part if part <= 0.04045 => part / 12.92,
                part => ((part + 0.055) / 1.055).powf(2.4),
            };
            0.2126 * part(color.red()) + 0.7152 * part(color.green()) + 0.0722 * part(color.blue())
        };
        // The contrast of WCAG.
        let contrast = |one: &str, other: &str| {
            let (one, other) = (light(one), light(other));
            (one.max(other) + 0.05) / (one.min(other) + 0.05)
        };
        for theme in &THEMES {
            let terminal = theme.terminal();
            assert!(contrast(&terminal[0], &terminal[1]) >= 4.0, "{}", theme.id);
            for (text, least) in [
                ("text", 6.0),
                ("quiet", 3.5),
                ("accent", 2.8),
                ("danger", 3.0),
            ] {
                for ground in ["ground", "list", "raised"] {
                    let found = contrast(&theme.color(text), &theme.color(ground));
                    assert!(found >= least, "{} {text} {ground} {found}", theme.id);
                }
            }
        }
    }
}
