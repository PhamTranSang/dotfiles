#!/usr/bin/env bash
# Install (or update) the Maia file manager from its GitHub release, then make
# it the default file manager. Safe to re-run.
#
#   ./install-maia.sh                 install + helper tools + default manager
#   WITH_TOOLS=0 ./install-maia.sh    skip the helper tools
#   WITH_PICKER=1 ./install-maia.sh   also use Maia as the Open/Save dialog
set -euo pipefail

RELEASES="https://github.com/yappologistic/Maia/releases"

# USB/drives, PDF, pictures, 7z. Maia runs without them, minus those features.
TOOLS=(udisks2 poppler imagemagick 7zip)

log() {
  printf '\n==> %s\n' "$*"
}

die() {
  printf 'Error: %s\n' "$*" >&2
  exit 1
}

check_system() {
  [[ -f /etc/arch-release ]] || die "this script is intended for Arch Linux."
  (( EUID != 0 )) || die "run it as your normal user; it calls sudo when needed."
  command -v wget >/dev/null || die "wget is missing: sudo pacman -S wget"

  ARCH="$(uname -m)"
  case "$ARCH" in
    x86_64 | aarch64) ;;
    *) die "Maia has no package for $ARCH." ;;
  esac
}

install_maia() {
  log "Looking up the latest Maia release"
  wget -qO "$TMP_DIR/SHA256SUMS" "$RELEASES/latest/download/SHA256SUMS" \
    || die "could not reach the Maia releases page."

  # The checksum list names every file of the release, version included.
  local package version installed
  package="$(grep -oE "maia-[0-9][0-9.]*-[0-9]+-$ARCH\.pkg\.tar\.zst$" "$TMP_DIR/SHA256SUMS")" \
    || die "the latest release has no pacman package for $ARCH."
  version="${package#maia-}"
  version="${version%"-$ARCH.pkg.tar.zst"}"

  installed="$(pacman -Q maia 2>/dev/null | cut -d' ' -f2 || true)"
  if [[ -n "$installed" ]] && (( $(vercmp "$installed" "$version") >= 0 )); then
    printf 'maia %s is already up to date.\n' "$installed"
    return
  fi

  log "Downloading $package"
  wget -q --show-progress -P "$TMP_DIR" "$RELEASES/download/v${version%-*}/$package"

  log "Checking its SHA-256"
  (cd "$TMP_DIR" && grep -F "  $package" SHA256SUMS | sha256sum --check --strict -)

  log "Installing maia $version"
  sudo pacman -U --needed "$TMP_DIR/$package"
}

install_tools() {
  log "Installing helper tools: ${TOOLS[*]}"
  sudo pacman -S --needed "${TOOLS[@]}"
}

configure_maia() {
  log "Configuring Maia"
  maia --set-default
  if [[ "${WITH_PICKER:-0}" == "1" ]]; then
    maia --set-picker
  fi
}

main() {
  check_system

  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "$TMP_DIR"' EXIT

  install_maia
  if [[ "${WITH_TOOLS:-1}" == "1" ]]; then
    install_tools
  fi
  configure_maia

  log "Done: $(maia --version)"
}

main "$@"
