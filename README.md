# Dotfiles

Personal Arch Linux + Sway (Wayland) dotfiles, with my own desktop apps in
[`apps/`](apps/README.md). There is one folder per program at the root.

## Setup

For a machine with Arch installed (e.g. via `archinstall`), as a normal user with
`sudo`:

```sh
git clone <repo-url> ~/dev/dotfiles
cd ~/dev/dotfiles
./bootstrap-arch.sh      # packages and services
./install-dotfiles.sh    # configs and desktop apps
```

Then reboot, and pick the Sway session in LightDM.

- `bootstrap-arch.sh` upgrades the system, installs `packages/native.txt`, the
  build tools, `yay` and
  `packages/aur.txt`, Oh My Zsh, and the VS Code extensions. It makes zsh the
  login shell and enables NetworkManager, seatd, LightDM, Docker, ufw,
  `fstrim.timer`, and the [Lotus](https://lotusinputmethod.github.io/) server.
  `ENABLE_SERVICES=0` skips the services.
- `install-dotfiles.sh` links the configs, builds the apps, and reloads Sway and
  Waybar. It installs no packages. Run `exec zsh` afterwards.

Both are safe to run again.

## Commands

| I want to | Run |
| --- | --- |
| Build and install the apps | `apps/install.sh` (one app: `apps/install.sh settings`) |
| Install or update the login screen | `./install-login-screen.sh` (undo: `--revert`) |
| Install or update Maia, the file manager | `./install-maia.sh` |
| Update the package and extension lists | `./refresh-packages.sh` |
| Clean up | `./cleanup.sh` (`--yes` to not be asked) |

`refresh-packages.sh` leaves out `*-debug` packages and what is listed in
`packages/ignore.txt`.

`cleanup.sh` removes `*.bak` files under `~/.config` and `~/.local`, empties the
trash, trims the pacman cache, core dumps and journal, and removes orphan
packages (`rust` is kept; see `KEEP_ORPHANS`).

## Editing configs

The config folders in `~/.config` are symlinks into this repo, so editing a
config is editing the repo: change it, commit, push.

`flameshot/` and `mimeapps.list` are **copies**, because programs rewrite them at
runtime. Change them in the repo, then run `./install-dotfiles.sh` again.

A real file in the way of a link is moved to `<name>.bak-<timestamp>`.

## Layout

| Path | What it is |
| --- | --- |
| `apps/` | Source of the desktop apps, see [apps/README.md](apps/README.md) |
| `sway/` | Sway config, scripts, wallpapers; `settings.conf` and `colors.*` are written by Settings |
| `waybar/`, `mako/`, `wofi/` | Bar, notifications, launcher |
| `alacritty/`, `tmux/`, `nvim/` | Terminal, [tmux](tmux/README.md), Neovim |
| `zsh/` | `zshrc`, `zprofile`, `zshenv`, linked into `~` |
| `vscode/` | `settings.json` and the list of extensions |
| `firefox/` | `userChrome.css` and `user.js`, linked into the Firefox profile |
| `fcitx5/` | Input method: Lotus (VNI) |
| `fontconfig/` | Font preferences |
| `flameshot/`, `mimeapps.list` | Screenshots, default apps (copied) |
| `applications/` | Desktop entries |
| `packages/` | Package lists |

## Troubleshooting

- **The login screen fails:** a text login appears. If you cannot log in at all,
  press Ctrl+Alt+F3, log in, and run `./install-login-screen.sh --revert`.
  Logs: `journalctl -t login-screen` and `journalctl -t sway`.
- **The lock screen fails:** `gtklock` takes over. Log: `/tmp/fun-lock.log`.
- **No sound on the right device:** pick an output in the quick panel, or list
  them with `~/.config/sway/scripts/audio-output list`.
