#!/usr/bin/env bash
# Builds the apps and puts them into ~/.local/bin.
#   ./install.sh             all
#   ./install.sh settings    only this one
# The login screen belongs to the system: ../install-login-screen.sh
set -uo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")" || exit
bin="$HOME/.local/bin"

if ! command -v cargo >/dev/null 2>&1 || ! command -v pkg-config >/dev/null 2>&1 ||
    ! pkg-config --exists gtk4 gtk4-layer-shell-0; then
  printf 'Apps not built: install cargo, pkg-config, gtk4 and gtk4-layer-shell.\n' >&2
  exit 1
fi

(( $# )) || set -- quick-panel settings task-manager lock-screen
failed=0
# One by one: an app that does not build must not hold back the others. The old
# version stays in place then.
for app in "$@"; do
  profile=release
  [[ $app == lock-screen ]] && profile=screen
  if cargo build --profile "$profile" --locked -p "$app"; then
    install -Dm755 -t "$bin" "target/$profile/$app" || failed=1
  else
    printf 'Could not build %s.\n' "$app" >&2
    failed=1
  fi
done
# The one that waits for a click is still the old version. The new one writes to
# the journal, not into this terminal.
if [[ " $* " == *" quick-panel "* ]] && pkill -u "$UID" -f 'quick-panel hidden$'; then
  setsid -f systemd-cat -t quick-panel "$bin/quick-panel" hidden </dev/null
fi
exit "$failed"
