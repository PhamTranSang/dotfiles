#!/usr/bin/env bash
# Replaces LightDM by greetd with apps/login-screen, from the next boot on.
#   ./install-login-screen.sh            install, or update after a change
#   ./install-login-screen.sh --revert   go back to LightDM
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
SOURCE="$SCRIPT_DIR/apps/login-screen"
TARGET=/usr/local/lib/login-screen
CONFIG=/etc/greetd/config.toml

if (( EUID == 0 )); then
  printf 'Run this as your own user; it asks for sudo itself.\n' >&2
  exit 1
fi

case "${1:-}" in
  --revert)
    # greetd first: both own display-manager.service.
    sudo systemctl disable greetd.service
    sudo systemctl enable lightdm.service
    printf 'LightDM is back from the next boot on.\n'
    exit
    ;;
  "") ;;
  *)
    printf 'Usage: %s [--revert]\n' "$0" >&2
    exit 1
    ;;
esac

(cd "$SCRIPT_DIR/apps" && cargo build --profile screen --locked -p login-screen)

sudo pacman -S --needed greetd greetd-agreety gtk4-layer-shell sway

# The user "greeter" cannot read this home directory.
sudo install -Dm755 -t "$TARGET" \
  "$SCRIPT_DIR/apps/target/screen/login-screen" "$SOURCE/greeter" "$SOURCE/session"
sudo install -Dm644 -t "$TARGET" "$SOURCE/sway.conf" \
  "$SCRIPT_DIR"/sway/backgrounds/sway-arch-night{,-21x9}.png
{ grep '^output .* mode ' "$SCRIPT_DIR/sway/settings.conf" || true; } |
  sudo install -m644 /dev/stdin "$TARGET/outputs.conf"

# Keep the config of the package, once.
if [[ -f "$CONFIG" && ! -e "$CONFIG.orig" ]]; then
  sudo cp -p "$CONFIG" "$CONFIG.orig"
fi
sudo install -Dm644 /dev/stdin "$CONFIG" <<TOML
# Written by install-login-screen.sh in the dotfiles.
[terminal]
vt = 1

[default_session]
command = "$TARGET/greeter $USER"
user = "greeter"
TOML

if systemctl is-enabled --quiet lightdm.service 2>/dev/null; then
  sudo systemctl disable lightdm.service
fi
sudo systemctl enable greetd.service

cat <<TEXT

The new login screen starts at the next boot. LightDM stays installed.
If you cannot log in: press Ctrl+Alt+F3, log in there, and run
  $SCRIPT_DIR/install-login-screen.sh --revert && sudo reboot
TEXT
