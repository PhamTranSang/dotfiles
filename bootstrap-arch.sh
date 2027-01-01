#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
NATIVE_PACKAGES="$SCRIPT_DIR/packages/native.txt"
AUR_PACKAGES="$SCRIPT_DIR/packages/aur.txt"
VSCODE_EXTENSIONS="$SCRIPT_DIR/vscode/extensions.txt"

log() {
  printf '\n==> %s\n' "$*"
}

require_arch() {
  if [[ ! -f /etc/arch-release ]]; then
    printf 'This bootstrap script is intended for Arch Linux.\n' >&2
    exit 1
  fi
}

require_files() {
  if [[ ! -f "$NATIVE_PACKAGES" || ! -f "$AUR_PACKAGES" ]]; then
    printf 'Package list files are missing under %s/packages.\n' "$SCRIPT_DIR" >&2
    exit 1
  fi
}

install_native_packages() {
  log "Installing official repository packages"
  sudo pacman -Syu --needed - < "$NATIVE_PACKAGES"
}

install_build_deps() {
  # install-dotfiles.sh builds the lock screen and the quick panel. Rust is not
  # tracked in native.txt, because it may also come from rustup.
  log "Installing build dependencies for the lock screen and the quick panel"
  sudo pacman -S --needed gcc pkgconf
  command -v cargo >/dev/null 2>&1 || sudo pacman -S --needed rust
}

install_yay_if_missing() {
  if command -v yay >/dev/null 2>&1; then
    return
  fi

  log "Installing yay from AUR"
  tmpdir="$(mktemp -d)"
  trap 'rm -rf "$tmpdir"' EXIT

  git clone https://aur.archlinux.org/yay.git "$tmpdir/yay"
  (
    cd "$tmpdir/yay"
    makepkg -si --needed --noconfirm
  )
}

install_aur_packages() {
  log "Installing AUR packages"
  mapfile -t packages < <(grep -vE '^(yay|yay-debug)$' "$AUR_PACKAGES")
  if (( ${#packages[@]} > 0 )); then
    yay -S --needed "${packages[@]}"
  fi
}

# zsh/zshrc loads it. Cloned as in its README, because its installer would
# replace ~/.zshrc.
install_oh_my_zsh() {
  if [[ -d "$HOME/.oh-my-zsh" ]]; then
    return
  fi

  log "Installing Oh My Zsh"
  git clone https://github.com/ohmyzsh/ohmyzsh.git "$HOME/.oh-my-zsh"
}

use_zsh() {
  if [[ "$(getent passwd "$(id -un)" | cut -d: -f7)" == */zsh ]]; then
    return
  fi

  log "Making zsh the login shell"
  sudo chsh -s /usr/bin/zsh "$(id -un)"
}

install_vscode_extensions() {
  if ! command -v code >/dev/null 2>&1 || [[ ! -f "$VSCODE_EXTENSIONS" ]]; then
    return
  fi

  log "Installing VS Code extensions"
  local extensions extension
  mapfile -t extensions < "$VSCODE_EXTENSIONS"
  for extension in "${extensions[@]}"; do
    # One that is gone from the marketplace must not stop the others.
    code --install-extension "$extension" ||
      printf 'Could not install the VS Code extension %s\n' "$extension" >&2
  done
}

enable_services() {
  log "Enabling common services"
  sudo systemctl enable NetworkManager.service
  sudo systemctl enable seatd.service
  # install-login-screen.sh replaces LightDM by greetd.
  systemctl is-enabled --quiet greetd.service 2>/dev/null ||
    sudo systemctl enable lightdm.service
  sudo systemctl enable docker.service
  sudo systemctl enable ufw.service
  sudo systemctl enable fstrim.timer
  # Vietnamese input, see https://lotusinputmethod.github.io/
  sudo systemctl enable "fcitx5-lotus-server@$(id -un).service"
}

main() {
  require_arch
  require_files
  install_native_packages
  install_build_deps
  install_yay_if_missing
  install_aur_packages
  install_oh_my_zsh
  use_zsh
  install_vscode_extensions

  if [[ "${ENABLE_SERVICES:-1}" == "1" ]]; then
    enable_services
  fi

  log "Done. Run ./install-dotfiles.sh, then reboot or log out/in before starting Sway."
}

main "$@"
