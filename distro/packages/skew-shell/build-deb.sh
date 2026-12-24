#!/usr/bin/env bash
# Build skew-shell_<version>_<arch>.deb: skew-shell, skew-control, skew-studio and the
# desktop entries of the two apps.
# Compiled: must be built on Debian 13 (see distro/packages/build-in-trixie.sh).
# Usage: distro/packages/skew-shell/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
# Separate build tree: shell/build is the developer's tree and keeps its own cache.
BUILD="${SKEW_PKG_BUILD_DIR:-$ROOT/target/pkg-build}/shell"
skew_require_trixie
ARCH=$(dpkg --print-architecture)
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

cmake -S "$ROOT/shell" -B "$BUILD" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build "$BUILD" -j"$(nproc)"
DESTDIR="$PKG" cmake --install "$BUILD" --prefix /usr

# The bundled layer-shell plugin (only built when LayerShellQt is absent) goes
# where Debian's Qt looks for Wayland shell integrations: under the multiarch libdir.
PLUGIN_SRC="$PKG/usr/lib/qt6/plugins/wayland-shell-integration"
if [ -d "$PLUGIN_SRC" ]; then
  MULTIARCH=$(dpkg-architecture -qDEB_HOST_MULTIARCH)
  mkdir -p "$PKG/usr/lib/$MULTIARCH/qt6/plugins"
  mv "$PLUGIN_SRC" "$PKG/usr/lib/$MULTIARCH/qt6/plugins/"
  rmdir "$PKG/usr/lib/qt6/plugins" "$PKG/usr/lib/qt6" 2>/dev/null || true
fi

for bin in skew-shell skew-control skew-studio skew-packages skew-greeter; do
  [ -x "$PKG/usr/bin/$bin" ] || { echo "cmake install did not produce $bin"; exit 1; }
done
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/bin/skew-shell" "$PKG/usr/bin/skew-control" "$PKG/usr/bin/skew-studio" "$PKG/usr/bin/skew-packages" "$PKG/usr/bin/skew-greeter"
install -m 755 "$ROOT/shell/greeter-session" "$PKG/usr/bin/skew-greeter-session"
# skew-greeter (running as greetd's _greetd user) remembers the last user here.
mkdir -p "$PKG/usr/lib/tmpfiles.d"
echo 'd /var/lib/skew-greeter 0755 _greetd _greetd -' > "$PKG/usr/lib/tmpfiles.d/skew-greeter.conf"
chmod 644 "$PKG/usr/lib/tmpfiles.d/skew-greeter.conf"

mkdir -p "$PKG/DEBIAN"
BINARIES=("$PKG/usr/bin/skew-shell" "$PKG/usr/bin/skew-control" "$PKG/usr/bin/skew-studio" "$PKG/usr/bin/skew-packages" "$PKG/usr/bin/skew-greeter")
for plugin in "$PKG"/usr/lib/*/qt6/plugins/wayland-shell-integration/*.so; do
  [ -f "$plugin" ] && BINARIES+=("$plugin")
done
SHLIBS=$(skew_shlibs_depends skew-shell "${BINARIES[@]}")
# QML modules are loaded by name at run time, so shlibdeps cannot see them.
# Skew.Forma is registered from C++ inside skew-shell and needs no package.
DEPENDS=$(skew_join_depends "$SHLIBS" "qt6-wayland, qt6-svg-plugins, layer-shell-qt, qml6-module-qtquick, qml6-module-qtquick-controls, qml6-module-qtquick-layouts, qml6-module-qtquick-window, qml6-module-qtquick-dialogs, qml6-module-qt-labs-folderlistmodel, pkexec, curl")
# Debian's Qt binding only suggests the daemon. Require it for the Updates page.
if [[ $SHLIBS == *libpackagekitqt6-* ]]; then
  DEPENDS=$(skew_join_depends "$DEPENDS" "packagekit")
fi
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "$ARCH" "$DEPENDS"
skew_build_deb "$PKG" "$OUT" "skew-shell_${VERSION}_${ARCH}"
