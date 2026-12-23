#!/usr/bin/env bash
# Usage: scripts/updates-test.sh [path/to/Debian-13/skew-control]
# Docker (rootless works) provides a disposable Debian root and private /run,
# PID and network namespaces. No host paths, buses or package databases mounted.
set -euo pipefail

control=${1:-"$(dirname "$0")/../shell/build/skew-control"}
[[ -x $control ]] || { echo "Build skew-control with PackageKit first: $control" >&2; exit 1; }

image=$(docker build -q - <<'DOCKER'
FROM debian:13-slim
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    dbus-x11 packagekit polkitd xvfb xauth xdotool expect dpkg-dev fonts-dejavu-core \
    qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-templates \
    qml6-module-qtquick-window qml6-module-qtqml-workerscript qml6-module-qtquick \
    libqt6svg6 libpackagekitqt6-1 qt6-qpa-plugins && rm -rf /var/lib/apt/lists/*
DOCKER
)
container=$(docker create -i --network none "$image" timeout 90 bash -s)
trap 'docker rm -f "$container" >/dev/null' EXIT
docker cp "$control" "$container:/usr/bin/skew-control"
docker start -ai "$container" <<'TEST'
set -euo pipefail
export LANG=C.UTF-8
chmod 755 /usr/bin/skew-control
umask 022
mkdir -p /repo /pkg/DEBIAN
for version in 1 2; do
    cat >/pkg/DEBIAN/control <<DEB
Package: skew-update-fixture
Version: $version
Architecture: all
Maintainer: Test <test@example.invalid>
Description: Update manager test fixture
DEB
    dpkg-deb --build /pkg "/tmp/fixture-$version.deb"
done
dpkg -i /tmp/fixture-1.deb
mv /tmp/fixture-2.deb /repo
cd /repo
dpkg-scanpackages . >Packages
gzip -kc Packages >Packages.gz
{
    echo "Date: $(date -Ru)"
    echo 'SHA256:'
    for f in Packages Packages.gz; do
        echo " $(sha256sum "$f" | cut -d' ' -f1) $(stat -c%s "$f") $f"
    done
} >Release
mv /etc/apt/sources.list.d/debian.sources /tmp/
echo 'deb [trusted=yes] file:/repo ./' >/etc/apt/sources.list

mkdir -p /run/dbus
dbus-daemon --system --fork
/usr/lib/polkit-1/polkitd --no-debug &
sleep 1
# GLib must report connectivity for PackageKit to refresh even a file: source.
GIO_USE_NETWORK_MONITOR=base /usr/libexec/packagekitd --keep-environment --verbose >/tmp/pk.log 2>&1 &
trap 'tail -40 /tmp/pk.log >&2' ERR

# There is no active logind seat, so Debian requests admin authentication.
# Use the stock text agent with a one-use container password, no policy changes.
useradd -m tester
password=$(cat /proc/sys/kernel/random/uuid)
echo "root:$password" | chpasswd
runuser -u tester -- env PASS="$password" QT_QUICK_BACKEND=software \
    xvfb-run -a dbus-run-session -- bash <<'USER'
set -euo pipefail
env -u PASS skew-control --section updates &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
SUBJECT=$pid expect -c '
    log_user 0
    set timeout -1
    spawn pkttyagent --process $env(SUBJECT)
    expect {
        -re "Password: " { after 150; send -- "$env(PASS)\r"; exp_continue }
    }
' &
window=$(timeout 10 xdotool search --sync --onlyvisible --name "Skew Control" | head -1)
sleep 1
xdotool mousemove --window "$window" 320 96 click 1
# Install is disabled until the refresh, listing and version lookup complete.
for attempt in {1..60}; do
    xdotool mousemove --window "$window" 474 96 click 1
    sleep 0.3
    if [[ $(dpkg-query -W -f='${Status} ${Version}' skew-update-fixture) == "install ok installed 2" ]]; then
        exit 0
    fi
done
echo 'Timed out waiting for version 2' >&2
exit 1
USER
grep -q 'RefreshCache method called: 1' /tmp/pk.log
grep -q 'UpdatePackages method called: skew-update-fixture;2;' /tmp/pk.log
echo "ok   Check for updates and Install updates upgraded skew-update-fixture from 1 to 2"
TEST
