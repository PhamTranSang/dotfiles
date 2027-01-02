# Desktop apps

One Cargo workspace (Rust + GTK4). `install-dotfiles.sh` builds it and puts the
programs into `~/.local/bin`; that needs `cargo` and `gtk4-layer-shell`. To build
by hand, run `./install.sh` here, or `./install.sh settings` for one app.

## Workspace

| Folder | What it is |
| --- | --- |
| `kit-ui` | The UI library: all components, layouts, and CSS. It gets data and callbacks, and knows nothing of the apps or of Sway |
| `desktop` | What the apps share besides UI: the connection to Sway, memory, and where the colors are |
| `devices` | Sound, network, and Bluetooth, for both the panel and Settings |
| `quick-panel` | The panel, the calendar, and the power menu of Waybar |
| `settings` | Settings |
| `task-manager` | Task manager |
| `lock-screen`, `login-screen` | Lock screen and login screen, with a style of their own |

`devices`, `quick-panel`, `settings`, and `task-manager` are built the same way:
`pages` puts components of `kit-ui` together, `services` talks to the system, and
`models`, where there is one, is only data. `app` is the window around the pages.
A new widget or CSS rule goes into `kit-ui`.

A module with nothing beside it is one file, `card.rs`. With tests, a style, or
parts of its own it is a folder: `calendar/mod.rs`, `calendar/tests.rs`,
`calendar/style.css`.

Settings writes the colors into `sway/colors.css` for the apps, Waybar, and wofi,
and into `colors.mako`, `colors.toml`, `colors.tmux`, and `colors.lua` beside it for
mako, Alacritty, tmux, and Neovim. The themes are in
[`settings/src/services/themes/mod.rs`](settings/src/services/themes/mod.rs).

To make a new app, copy the `Cargo.toml` of `settings` into a new folder, add
the folder to `members` in `apps/Cargo.toml` and to the list in
`apps/install.sh`, call `kit_ui::theme::load(&desktop::colors_file())`, and open a
`kit_ui::Shell` with its pages.

## Settings

Right-click the volume, network, or Bluetooth module of Waybar, press **All
settings** in the panel, or open it from the app menu. `settings PAGE` opens one
page: `sound`, `network`, `bluetooth`, `appearance`, `display`, `wallpaper`, `lock`,
`input`, `defaults`, or `startup`.

- **Sound**: outputs, microphone, the volume of each app, and device modes.
- **Network**: automatic or fixed IP address, DNS, Wi-Fi (scan, password,
  forget), and switching saved VPNs on and off. If a connection does not come up
  with new IP settings, the old ones are restored. Use `nmcli` or `nmtui` to
  create a VPN or to join a Wi-Fi network with a company login.
- **Bluetooth**: pair, connect, rename, and forget devices.
- **Appearance**: theme, accent color, window borders, and the shape, color, and
  size of the mouse pointer. The last swatch opens a color wheel with sliders,
  the hex code, and a dropper that takes a color from the screen. Every installed pointer theme is in the list. One in another color
  is a copy in `~/.local/share/icons`, which `settings restore` makes again on a
  new machine.
- **Display**: resolution, refresh rate, scale, rotation, and the place of each
  monitor. Without an answer within 15 seconds, the old settings come back.
- **Wallpaper**: a picture for each monitor. The lock screen keeps its own.
- **Lock & sleep**: when to lock, turn off the monitors, and suspend.
- **Keyboard & mouse**: key repeat, mouse speed, and scrolling.
- **Default apps**: these go to `~/.config/mimeapps.list`, which
  `install-dotfiles.sh` replaces; copy the file into the repo to keep a change.
- **Startup apps**: what starts at login, except the parts of the desktop itself.

Everything about Sway goes to `sway/settings.conf`, so a change shows up in
`git diff`. You can edit that file by hand, with each setting on one line.

## Task manager

Click the CPU graph on Waybar or press Ctrl+Shift+Escape to open
[`task-manager`](task-manager). The same keys close it again.

- **Processes**: apps with a window, then everything in the background. The
  arrow shows the processes of an app. CPU is the share of the whole machine.
- **Performance**: graphs of CPU, memory, disk, network, and GPU. On Intel, the
  line of the GPU is the time in which it did not sleep, which also counts Sway;
  the dashed line is the work for your own programs. The kernel does not show
  how much of it is Sway.
- **Details**: every process with its PID, user, and command.
- **Services**: the systemd services of your session and of the system, with
  Start, Stop, and Restart. For those of the system it asks for your password
  and runs `sudo systemctl`; sudo remembers it for a few minutes. Services that
  hold the session, such as `greetd`, cannot be stopped. This does not change
  what starts at boot; use `systemctl enable` or `disable` for that.
- **Startup apps**: what Sway starts at login, with the file and line that say
  so. Switch apps on and off in Settings.

Type to filter. Esc clears the filter, and without one closes the window.
**End task** or Delete asks
the program to quit, without a confirmation; if it is still there after three
seconds, the button becomes **Force kill**. Processes of other users and those
that hold the session, such as Sway, cannot be ended here. Disk use is only
known for your own processes. On a text console, use `htop`.

## Quick panel

Click the Waybar volume, network, or Bluetooth module to open the quick settings
panel ([`quick-panel`](quick-panel)). The power button opens the power
menu from the same app; its actions run at once, without a confirmation. The
clock opens a month calendar: scroll or use the arrow keys to change the month
(up and down change the year), Home returns to today. Below each day is the
Vietnamese lunar day, for the years 1968 to 2053; `1/6+` starts a leap month.
So that these open at once, Sway starts `quick-panel hidden` at login, which
waits without a window and takes about 23 MB.

The panel lists the outputs that PipeWire reports as currently available. It reads
card ports and sinks at runtime, so monitor, speaker, and Bluetooth names are
not tied to this workstation. Unavailable ports are hidden. Selecting an output
switches its card profile if needed, sets it as the default, and moves active
streams. The selection is saved under `$XDG_STATE_HOME/sway/audio-output` (or
`~/.local/state/sway/audio-output`).

## Lock screen

Sway locks with `sway/scripts/fun-lock`, which starts
[`lock-screen`](lock-screen), a Rust + GTK4 app. A clock and a Pacman
game that plays by itself stand on the desktop wallpaper; any key pauses the
game and shows the password form below the clock, and Esc goes back to the
game. PAM checks the password with the rules in
`/etc/pam.d/login`.

If the app is not built or crashes, `fun-lock` starts `gtklock` instead. The
session stays locked in between, because Sway holds the lock until a locker
releases it. Messages go to `/tmp/fun-lock.log`.

`install-dotfiles.sh` builds the app for you. To rebuild by hand:

```sh
./install.sh lock-screen
```

The time until the lock is in Settings, under **Lock & sleep**.

By default, Sway locks after 5 minutes but leaves the monitors on. On the
original LG DisplayPort setup, turning the monitor off could leave its audio
silent; **Lock & sleep** in Settings can turn them off on other hardware.

## Login screen

[`login-screen`](login-screen) shows the same picture before the
login. It runs under [greetd](https://man.sr.ht/~kennylevinsen/greetd/) in
place of LightDM, and is a separate step because it changes the system:

```sh
../install-login-screen.sh           # install, or update after a change
../install-login-screen.sh --revert  # go back to LightDM
```

Both take effect at the next boot. The files go to
`/usr/local/lib/login-screen`, because greetd's user cannot read your home
directory; run the script again after changing the login screen, the wallpapers,
or the monitors in Settings.

If the login screen fails, a text login appears instead. If you cannot log in at
all, press Ctrl+Alt+F3, log in there, and run the `--revert` command. Messages:
`journalctl -t login-screen` for the login screen, `journalctl -t sway` for the
session.
