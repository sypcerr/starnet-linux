#!/usr/bin/env bash
# Exercise the real installer and CLI using a tiny disposable bundle.
set -euo pipefail
cd "$(dirname "$0")/.."
umask 022
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
export HOME="$scratch/user home" XDG_DATA_HOME="$scratch/data"
pkg="$scratch/pkg"
app="$pkg/usr/lib/StarNet"
mkdir -p "$pkg/DEBIAN" "$pkg/usr/bin" "$app/sidecar" "$app/bin" "$pkg/usr/share/icons/hicolor/128x128/apps"
cat > "$pkg/DEBIAN/control" <<CONTROL
Package: star-net
Version: 0.16.0
Architecture: $(dpkg --print-architecture)
Maintainer: Test <test@example.org>
Description: Linux installer fixture
CONTROL
cp /bin/true "$pkg/usr/bin/skynet-desktop"
touch "$app/sidecar/index.js" "$app/bin/starnet.js" "$pkg/usr/share/icons/hicolor/128x128/apps/skynet-desktop.png"
cp bin/starnet "$app/bin/"
cat > "$pkg/usr/bin/starnet-node" <<'NODE'
#!/bin/sh
test -f "$1" && test "$2" = "--help" && echo bundled
NODE
chmod +x "$pkg/usr/bin/starnet-node"
dpkg-deb --root-owner-group -b "$pkg" "$scratch/test.deb"
dest="$HOME/.local/opt/starnet-0.16.0"
entry="$XDG_DATA_HOME/applications/starnet.desktop"
install_app() { bash scripts/install-linux.sh "$scratch/test.deb"; }
printf '#!/bin/sh\nexit 1\n' > "$scratch/desktop-file-validate"
chmod +x "$scratch/desktop-file-validate"
if PATH="$scratch:$PATH" install_app; then exit 1; fi
[[ ! -e "$dest" && ! -e "$entry" ]]
install_app
[[ -f "$entry" ]]
if install_app; then exit 1; fi
cp "$scratch/desktop-file-validate" "$scratch/node"
ln -s /usr/bin/dirname "$scratch/dirname"
[[ "$(PATH="$scratch" /bin/sh "$dest/usr/lib/StarNet/bin/starnet" --help)" == bundled ]]
echo 'Linux package checks passed'
