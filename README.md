# Dotfiles

Personal Arch Linux + Sway (Wayland) dotfiles.

Everything is organized as one folder per app at the repository root. There are
three helper scripts:

| Script | What it does |
| --- | --- |
| `bootstrap-arch.sh` | Installs packages and enables services on a fresh Arch box |
| `install-dotfiles.sh` | Places the config files into `~/.config` and builds the lock screen and the quick panel |
| `refresh-packages.sh` | Regenerates the package lists from what is currently installed |

## 1. Set up a fresh machine

Assumes Arch is already installed (e.g. via `archinstall`) and you are logged in
as your normal user with `sudo` access.

```sh
git clone <repo-url> ~/dev/dotfiles
cd ~/dev/dotfiles

./bootstrap-arch.sh      # install packages + enable services
./install-dotfiles.sh    # put configs in place + build the lock screen and panel
```

Then reboot (or log out and back in). LightDM will start and you can pick the
Sway session.

**Install packages but don't touch systemd services:**

```sh
ENABLE_SERVICES=0 ./bootstrap-arch.sh
```

### What `bootstrap-arch.sh` installs

- Official packages from `packages/native.txt` (`pacman -Syu --needed`)
- Build tools for the desktop apps: `gcc`, `pkgconf`, and
  `rust` if there is no `cargo` yet
- `yay` (built from source if missing), then AUR packages from `packages/aur.txt`
- [Oh My Zsh](https://github.com/ohmyzsh/ohmyzsh) into `~/.oh-my-zsh`, if missing,
  and zsh as the login shell
- The VS Code extensions from `vscode/extensions.txt`
- Enables: NetworkManager, seatd, LightDM, Docker, ufw, the `fstrim` timer, and
  the server of [Lotus](https://lotusinputmethod.github.io/) (Vietnamese input)

All installs use `--needed`, so anything already present is **skipped, never
re-installed or errored**. It is always safe to re-run.

### What `install-dotfiles.sh` does

- **Symlinks** each config folder to `~/.config/<app>/` (alacritty, sway,
  mako, waybar, wofi, fcitx5) so edits are live — see §2
- **Symlinks** the desktop entries in `applications/` into
  `~/.local/share/applications/`
- **Symlinks** `zsh/zshrc`, `zsh/zprofile` and `zsh/zshenv` to `~/.zshrc`,
  `~/.zprofile` and `~/.zshenv`
- **Symlinks** `vscode/settings.json` to `~/.config/Code/User/settings.json`
  (only this file: VS Code keeps its caches in the same folder)
- **Copies** `flameshot/` and `mimeapps.list` (these get rewritten at runtime —
  see §2)
- Makes `sway/scripts/*` executable
- Builds the desktop apps in `apps/` with `cargo` and installs them in
  `~/.local/bin`
- Refreshes the font cache (`fc-cache`) and reloads Sway/Waybar if they are
  running, so changes apply immediately. **The shell is the exception** — a
  script can't re-source into your live shell, so run `exec zsh` (or open a new
  terminal) yourself.

> **Installing packages is a separate step.** `install-dotfiles.sh` only places
> config and reloads apps; it never installs packages (so it needs no sudo).
> Packages — fonts included — come from `bootstrap-arch.sh` reading
> `packages/*.txt`. To pull in a single new package now, just
> `sudo pacman -S <name>`.

It is safe to re-run: an already-correct symlink is left alone, and any real
file it needs to replace is moved to `<name>.bak-<timestamp>` first.

---

## 2. Editing configs day to day

`install-dotfiles.sh` symlinks the config folders in `~/.config` back into this
repo, so editing a config *is* editing the repo — no copying back and forth:

```
~/.config/sway      -> ~/dev/dotfiles/sway
~/.config/waybar    -> ~/dev/dotfiles/waybar
~/.config/mako      -> ~/dev/dotfiles/mako
~/.config/wofi      -> ~/dev/dotfiles/wofi
~/.config/alacritty -> ~/dev/dotfiles/alacritty
```

Typical loop:

```sh
# edit e.g. ~/.config/sway/config (same file as ~/dev/dotfiles/sway/config)
cd ~/dev/dotfiles
git add -A
git commit -m "sway: ..."
git push
```

> **`flameshot/` and `mimeapps.list` are copied, not symlinked.** Both get
> rewritten at runtime — flameshot rewrites `flameshot.ini` when you change a
> setting, and file managers / `xdg-mime` rewrite `mimeapps.list` when you change
> a default app. Symlinking them would leave the repo permanently "dirty" and
> could drop important values (e.g. flameshot's `useGrimAdapter`). Update them in
> the repo manually, then re-run `./install-dotfiles.sh`.

---

## 3. Keeping the package lists up to date

After installing or removing packages, regenerate the lists:

```sh
./refresh-packages.sh
```

This writes:

- `packages/native.txt` — explicitly installed official packages (`pacman -Qqen`)
- `packages/aur.txt` — explicitly installed AUR packages (`pacman -Qqem`)
- `vscode/extensions.txt` — installed VS Code extensions

Two kinds of entries are filtered out automatically:

- **`*-debug` packages** — noise from AUR debug builds.
- **Anything listed in `packages/ignore.txt`** — packages a fresh `archinstall`
  already provides (base system, kernel, bootloader, microcode). No point
  tracking them here.

Want to keep or drop a package from the tracked list? Edit
`packages/ignore.txt` and re-run `./refresh-packages.sh`. Removing something from
the tracked list never breaks a re-install — `bootstrap-arch.sh` uses `--needed`.

---

## 4. Cleaning up junk

```sh
./cleanup.sh            # interactive (pacman confirms before removing)
./cleanup.sh --yes      # don't ask
```

It removes, in order:

1. Leftover `*.bak` / `*.bak-*` files under `~/.config` and `~/.local` (never
   the repo itself).
2. The trash (`~/.local/share/Trash`).
3. Old packages in the pacman cache — keeps the 2 most recent versions of each
   installed package and drops everything for uninstalled ones (via `paccache`,
   installing `pacman-contrib` if needed).
4. Systemd core dumps (`/var/lib/systemd/coredump`).
5. Orphan packages (installed as dependencies, now needed by nothing). Build
   tools listed in `KEEP_ORPHANS` (default `rust`) are kept — override
   with e.g. `KEEP_ORPHANS="rust cmake" ./cleanup.sh`.
6. Systemd journal logs down to 200 MB.

Safe to re-run any time.

## 5. Lock screen

Sway locks with `sway/scripts/fun-lock`, which starts
[`apps/lock-screen`](apps/lock-screen), a Rust + GTK4 app. A clock and a Pacman
game that plays by itself stand on the desktop wallpaper; any key pauses the
game and shows the password form below the clock, and Esc goes back to the
game. PAM checks the password with the rules in
`/etc/pam.d/login`.

If the app is not built or crashes, `fun-lock` starts `gtklock` instead. The
session stays locked in between, because Sway holds the lock until a locker
releases it. Messages go to `/tmp/fun-lock.log`.

`install-dotfiles.sh` builds the app for you. To rebuild by hand:

```sh
apps/install.sh lock-screen
```

The time until the lock is in Settings, under **Lock & sleep**.

### Login screen

[`apps/login-screen`](apps/login-screen) shows the same picture before the
login. It runs under [greetd](https://man.sr.ht/~kennylevinsen/greetd/) in
place of LightDM, and is a separate step because it changes the system:

```sh
./install-login-screen.sh            # install, or update after a change
./install-login-screen.sh --revert   # go back to LightDM
```

Both take effect at the next boot. The files go to
`/usr/local/lib/login-screen`, because greetd's user cannot read your home
directory; run the script again after changing the login screen, the wallpapers,
or the monitors in Settings.

If the login screen fails, a text login appears instead. If you cannot log in at
all, press Ctrl+Alt+F3, log in there, and run the `--revert` command. Messages:
`journalctl -t login-screen` for the login screen, `journalctl -t sway` for the
session.

---

## 6. Repository layout

| Repo path | Installed to | Purpose |
| --- | --- | --- |
| `sway/` | `~/.config/sway/` | Sway config, scripts, wallpapers |
| `sway/settings.conf` | `~/.config/sway/settings.conf` | What the Settings app writes; `sway/config` includes it |
| `sway/colors.*` | `~/.config/sway/` | The colors of the theme; Settings writes them |
| `apps/` | `~/.local/bin/` (built) | The desktop apps, source (Rust + GTK4), see [Apps](#apps) |
| `waybar/` | `~/.config/waybar/` | Waybar config, style, and helper scripts |
| `mako/` | `~/.config/mako/` | Notification style |
| `wofi/` | `~/.config/wofi/` | Wofi launcher config and style |
| `alacritty/` | `~/.config/alacritty/` | Terminal config |
| `fontconfig/` | `~/.config/fontconfig/` | Font preferences (Noto + emoji fallback) |
| `tmux/` | `~/.config/tmux/` | tmux config + usage guide ([`tmux/README.md`](tmux/README.md)) |
| `nvim/` | `~/.config/nvim/` | Plain Neovim (lazy.nvim): Rust/Go LSP, treesitter, conform, gitsigns, custom statusline |
| `zsh/zshrc` | `~/.zshrc` | Zsh config (oh-my-zsh + zsh-autosuggestions) |
| `zsh/zprofile` | `~/.zprofile` | Login shell environment (fcitx input method) |
| `zsh/zshenv` | `~/.zshenv` | Adds `~/.cargo/bin` to `PATH` if rustup is installed |
| `flameshot/` | `~/.config/flameshot/` | Screenshot tool config (copy only, see §2) |
| `fcitx5/` | `~/.config/fcitx5/` | Input method: Lotus (VNI), hotkeys, mode per app |
| `vscode/extensions.txt` | — | VS Code extensions to install |
| `applications/` | `~/.local/share/applications/` | Desktop entries and launcher overrides |
| `mimeapps.list` | `~/.config/mimeapps.list` | Default application associations |
| `packages/native.txt` | — | Official Arch packages to install |
| `packages/aur.txt` | — | AUR packages to install |
| `packages/ignore.txt` | — | Packages excluded from the tracked lists |

---

## Quick reference

| I want to… | Run |
| --- | --- |
| Set up a brand new machine | `./bootstrap-arch.sh && ./install-dotfiles.sh` |
| Install or update Maia (file manager) | `./install-maia.sh` (after `install-dotfiles.sh`) |
| Install packages, skip services | `ENABLE_SERVICES=0 ./bootstrap-arch.sh` |
| Save a config change | edit → `git add -A && git commit && git push` |
| Update package lists | `./refresh-packages.sh` |
| Clean junk (cache, orphans, logs) | `./cleanup.sh` |
| Build and install the desktop apps | `apps/install.sh` (one of them: `apps/install.sh settings`) |
| Install or update the login screen | `./install-login-screen.sh` (undo with `--revert`) |

### Apps

`apps/` is one Cargo workspace. `install-dotfiles.sh` builds it and puts the
programs into `~/.local/bin`; that needs `cargo` and `gtk4-layer-shell`.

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
[`apps/settings/src/services/themes/mod.rs`](apps/settings/src/services/themes/mod.rs).

To make a new app, copy the `Cargo.toml` of `settings` into a new folder, add
the folder to `members` in `apps/Cargo.toml` and to the list in
`apps/install.sh`, call `kit_ui::theme::load(&desktop::colors_file())`, and open a
`kit_ui::Shell` with its pages.

### Settings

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

### Task manager

Click the CPU graph on Waybar or press Ctrl+Shift+Escape to open
[`apps/task-manager`](apps/task-manager). The same keys close it again.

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

### Audio output recovery

Click the Waybar volume, network, or Bluetooth module to open the quick settings
panel ([`apps/quick-panel`](apps/quick-panel)). The power button opens the power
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

On a new machine, pick an output once to save a local preference. The old
workstation-specific saved values (`lg`, `arzopa`, etc.) are ignored, leaving
the current PipeWire default unchanged. To see the outputs available now:

```sh
~/.config/sway/scripts/audio-output list
```

By default, Sway locks after 5 minutes but leaves the monitors on. On the
original LG DisplayPort setup, turning the monitor off could leave its audio
silent; **Lock & sleep** in Settings can turn them off on other hardware.

See [`sway/scripts/audio-output`](sway/scripts/audio-output) for the output and
restore commands.
