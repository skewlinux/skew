#!/usr/bin/env bash
# Install the Rust toolchain pinned in rust-toolchain.toml with rustup, for
# release builds on Debian 13 (whose rustc is too old for the locked crates).
# Used by distro/packages/build-in-trixie.sh and .github/workflows/packages.yml.
# rustup-init comes over HTTPS from static.rust-lang.org (the official source).
# Usage: distro/packages/install-rust.sh   (installs into $CARGO_HOME, default ~/.cargo)
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
channel=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$ROOT/rust-toolchain.toml")
[ -n "$channel" ] || { echo "no channel in rust-toolchain.toml" >&2; exit 1; }
case "$(uname -m)" in
  x86_64) triple=x86_64-unknown-linux-gnu ;;
  aarch64) triple=aarch64-unknown-linux-gnu ;;
  *) echo "unsupported machine $(uname -m)" >&2; exit 1 ;;
esac
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
curl --proto '=https' --tlsv1.2 -sSf -o "$tmp/rustup-init" \
  "https://static.rust-lang.org/rustup/dist/$triple/rustup-init"
chmod +x "$tmp/rustup-init"
RUSTUP_INIT_SKIP_PATH_CHECK=yes "$tmp/rustup-init" -y -q --no-modify-path --profile minimal --default-toolchain "$channel"
"${CARGO_HOME:-$HOME/.cargo}/bin/rustc" --version
