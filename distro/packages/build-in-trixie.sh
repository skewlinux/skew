#!/usr/bin/env bash
# Build every package listed in .github/packages.tsv inside a Debian 13 (trixie)
# chroot, so compiled packages link against trixie libraries, not this host's.
#
# Creates the chroot with debootstrap on first use and reuses it afterwards
# (target/trixie-chroot, or SKEW_TRIXIE_CHROOT). The repository is bind-mounted
# at /src and the outdir at /out. Cargo and Go fetch crates and modules over
# the network inside the chroot (debootstrap needs the mirror anyway), using
# --locked, so no vendoring step is needed. The chroot's build caches (cargo
# target, cmake tree) live inside it so they never mix with host artifacts.
#
# Needs root, debootstrap, debian-archive-keyring and network access to a Debian mirror.
# Usage: sudo distro/packages/build-in-trixie.sh [outdir]   (default: target/trixie-debs)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
OUT=${1:-$ROOT/target/trixie-debs}
CHROOT=${SKEW_TRIXIE_CHROOT:-$ROOT/target/trixie-chroot}
MIRROR=${SKEW_MIRROR:-http://deb.debian.org/debian}
KEYRING=${SKEW_KEYRING:-/usr/share/keyrings/debian-archive-keyring.gpg}
[ "$(id -u)" = 0 ] || { echo "run as root"; exit 1; }
[ -r "$KEYRING" ] || { echo "Debian archive keyring not found at $KEYRING (install debian-archive-keyring or set SKEW_KEYRING)"; exit 1; }

# Build dependencies: shared with the release workflow. Rust comes from rustup
# (install-rust.sh), not Debian: trixie's rustc is too old for the locked crates.
mapfile -t BUILD_DEPS < <(sed 's/#.*//; /^[[:space:]]*$/d' "$HERE/build-deps.txt")

. "$ROOT/distro/packages/lib/trixie-chroot.sh"
skew_ensure_trixie_chroot "$CHROOT" "$MIRROR" "$KEYRING" || exit 1

mounted=()
cleanup() { for ((i=${#mounted[@]}-1; i>=0; i--)); do umount -l "${mounted[i]}" || true; done; }
trap cleanup EXIT
mkdir -p "$OUT" "$CHROOT/src" "$CHROOT/out"
for m in proc sys dev; do
  mount --rbind "/$m" "$CHROOT/$m"; mounted+=("$CHROOT/$m")
done
mount --bind "$ROOT" "$CHROOT/src"; mounted+=("$CHROOT/src")
mount --bind "$OUT" "$CHROOT/out"; mounted+=("$CHROOT/out")
cp /etc/resolv.conf "$CHROOT/etc/resolv.conf"
# Behind a TLS-intercepting proxy, cargo and go need its CA inside the chroot:
# SKEW_EXTRA_CA=/path/to/ca.pem is copied in and used for their downloads.
extra_env=()
if [ -n "${SKEW_EXTRA_CA:-}" ]; then
  cp "$SKEW_EXTRA_CA" "$CHROOT/etc/skew-extra-ca.pem"
  extra_env=(SSL_CERT_FILE=/etc/skew-extra-ca.pem CURL_CA_BUNDLE=/etc/skew-extra-ca.pem CARGO_HTTP_CAINFO=/etc/skew-extra-ca.pem)
fi

chroot "$CHROOT" env DEBIAN_FRONTEND=noninteractive apt-get update -q
chroot "$CHROOT" env DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends "${BUILD_DEPS[@]}"

chroot "$CHROOT" env "${extra_env[@]}" CARGO_HOME=/var/cache/skew/cargo RUSTUP_HOME=/var/cache/skew/rustup \
  /bin/bash -c "cd /src && distro/packages/install-rust.sh"

# ISO builds version their packages "<VERSION>~dev.<UTC time>.g<commit>":
# "~" sorts before everything in Debian versions, so the tagged release of
# the same VERSION (published to the Skew mirror) is newer and replaces it
# through Updates, and each newer dev build still sorts above the last.
suffix=${SKEW_VERSION_SUFFIX:-}
if [ -n "$suffix" ] && ! printf '%s' "$suffix" | grep -Eq '^~[A-Za-z0-9.+~]+$'; then
  echo "SKEW_VERSION_SUFFIX '$suffix' is not a Debian version suffix starting with ~" >&2
  exit 1
fi

# Every build script in the release manifest, in manifest order.
scripts=$(awk 'NF == 3 && $1 !~ /^#/ { print $3 }' "$ROOT/.github/packages.tsv")
for script in $scripts; do
  echo "== $script"
  chroot "$CHROOT" env "${extra_env[@]}" CARGO_HOME=/var/cache/skew/cargo RUSTUP_HOME=/var/cache/skew/rustup PATH=/var/cache/skew/cargo/bin:/usr/local/bin:/usr/bin:/bin CARGO_TARGET_DIR=/var/cache/skew/cargo-target \
    SKEW_PKG_BUILD_DIR=/var/cache/skew/pkg-build SKEW_VERSION_SUFFIX="$suffix" \
    /bin/bash -c "cd /src && ./$script /out"
done
echo "packages in $OUT:"
ls -1 "$OUT"/*.deb
