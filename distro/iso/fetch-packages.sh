#!/usr/bin/env bash
# Download the exact candidate packages via APT, without installing them or
# trusting the runner's sources. The public mirror must work for installed VMs.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
arch=$(dpkg --print-architecture)
out=${1:-$root/target/trixie-debs}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/lists/partial" "$work/parts" "$out"
touch "$work/status"
sed "s|^Signed-By: .*|Signed-By: $root/distro/apt/skew-archive-keyring.asc|" \
  "$root/distro/apt/skew.sources" > "$work/skew.sources"
cat > "$work/apt.conf" <<CONF
Dir::Etc::Parts "$work/parts";
Dir::Etc::main "-";
Dir::Etc::sourcelist "$work/skew.sources";
Dir::Etc::sourceparts "-";
Dir::State::lists "$work/lists";
Dir::State::status "$work/status";
Dir::Cache "$work";
Acquire::Languages "none";
Acquire::Retries "3";
CONF
export APT_CONFIG="$work/apt.conf"
apt-get update --error-on=any
packages=()
while read -r name kind script; do
  case "$name" in ''|'#'*) continue ;; esac
  packages+=("$name=$(cat "$root/${script%/*}/VERSION")")
done < "$root/.github/packages.tsv"
(cd "$work" && apt-get download "${packages[@]}")
"$root/distro/iso/packages.sh" "$arch" "$work"
install -m644 "$work"/*.deb "$out/"
