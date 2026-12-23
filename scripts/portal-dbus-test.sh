#!/usr/bin/env bash
# Runtime test for the xdg-desktop-portal Settings backend served by skew-themed
# (themed/src/portal.rs) on a private session bus: D-Bus activation under the
# portal name, ReadAll/Read namespace handling, the version property, and
# SettingChanged signals when the theme changes. Needs dbus-daemon + gdbus + dbus-monitor.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q -p skew-themed
work="$(mktemp -d)"
trap 'pkill -f "$PWD/target/debug/skew-themed serve" 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir -p "$work/svc" "$work/home/.config"
for unit in org.skewlinux.Theme1 org.freedesktop.impl.portal.desktop.skew; do
  sed "s#/usr/bin/skew-themed#$PWD/target/debug/skew-themed#" \
    "distro/session/dbus/$unit.service" >"$work/svc/$unit.service"
done
cat >"$work/bus.conf" <<BUS
<busconfig><type>session</type><listen>unix:tmpdir=$work</listen>
<servicedir>$work/svc</servicedir>
<policy context="default"><allow send_destination="*" eavesdrop="true"/>
<allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
BUS

cat >"$work/run.sh" <<'EOS'
set -euo pipefail
PORTAL=org.freedesktop.impl.portal.desktop.skew
IFACE=org.freedesktop.impl.portal.Settings
fail() { echo "FAIL: $*"; exit 1; }
ok() { echo "ok   $1"; }
portal() { gdbus call --session --dest "$PORTAL" --object-path /org/freedesktop/portal/desktop --method "$@"; }
theme() { gdbus call --session --dest org.skewlinux.Theme1 --object-path /org/skewlinux/Theme1 --method "$@"; }
# Number of SettingChanged signals whose body names KEY with "uint32 VALUE".
changed() {
  awk -v key="\"$1\"" -v val="uint32 $2" '
    function flush() { if (b ~ /member=SettingChanged/ && index(b, key) && index(b, val)) n++; b = "" }
    /^signal time=/ { flush() }
    { b = b "\n" $0 }
    END { flush(); print n + 0 }' "$3"
}

dbus-monitor --session "type='signal',interface='$IFACE'" >"$WORK/monitor.txt" 2>&1 &
mon=$!
trap 'kill "$mon" 2>/dev/null || true' EXIT

# Check 1: D-Bus activation under the portal name; default theme is dark (1).
out="$(portal org.freedesktop.impl.portal.Settings.Read org.freedesktop.appearance color-scheme 2>&1)" \
  || fail "Read color-scheme (activation): $out"
case "$out" in *"uint32 1"*) ok "Read color-scheme activates the service, dark default" ;;
  *) fail "Read color-scheme: got $out" ;;
esac

# Check 2: ReadAll of org.freedesktop.* carries the four appearance keys.
out="$(portal org.freedesktop.impl.portal.Settings.ReadAll "['org.freedesktop.*']" 2>&1)" \
  || fail "ReadAll freedesktop: $out"
for key in color-scheme accent-color contrast reduced-motion; do
  case "$out" in *"'$key'"*) ;; *) fail "ReadAll freedesktop lacks $key: $out" ;; esac
done
ok "ReadAll org.freedesktop.* has color-scheme, accent-color, contrast, reduced-motion"

# Check 3: ReadAll of an unserved namespace is empty.
out="$(portal org.freedesktop.impl.portal.Settings.ReadAll "['org.kde.*']" 2>&1)" \
  || fail "ReadAll kde: $out"
case "$out" in "({},)"|"(@a{sa{sv}} {},)") ok "ReadAll org.kde.* is empty" ;; *) fail "ReadAll org.kde.*: got $out" ;; esac

# Check 3b: GTK reads the title-bar button layout from here (D-026): it must
# include minimize, or GTK/libadwaita apps fall back to "menu:close".
out="$(portal org.freedesktop.impl.portal.Settings.Read org.gnome.desktop.wm.preferences button-layout 2>&1)" \
  || fail "Read button-layout: $out"
case "$out" in *"icon:minimize,maximize,close"*) ok "Read button-layout has minimize, maximize, close" ;;
  *) fail "Read button-layout: got $out" ;; esac

# Check 4: Read of an unknown key fails.
if out="$(portal org.freedesktop.impl.portal.Settings.Read org.freedesktop.appearance no-such-key 2>&1)"; then
  fail "Read unknown key succeeded: $out"
fi
ok "Read of an unknown key fails"

# Check 5: the interface version is 2.
out="$(portal org.freedesktop.DBus.Properties.Get "$IFACE" version 2>&1)" \
  || fail "Properties.Get version: $out"
case "$out" in *"uint32 2"*) ok "version property is 2" ;; *) fail "version: got $out" ;; esac

# The monitor was started before the change; give it time to install its match.
sleep 1

# Check 6: light appearance reaches Read and emits SettingChanged for color-scheme.
theme org.skewlinux.Theme1.SetAppearance light >/dev/null 2>&1 || fail "SetAppearance light"
seen=no
for _ in 1 2 3 4 5 6 7 8; do
  out="$(portal org.freedesktop.impl.portal.Settings.Read org.freedesktop.appearance color-scheme 2>&1)" || true
  case "$out" in *"uint32 2"*) seen=yes; break ;; esac
  sleep 0.5
done
[ "$seen" = yes ] || fail "color-scheme did not become 2 within 4 s: $out"
ok "Read color-scheme is 2 after SetAppearance light"
for _ in 1 2 3 4 5 6 7 8; do
  [ "$(changed color-scheme 2 "$WORK/monitor.txt")" -ge 1 ] && break
  sleep 0.5
done
n="$(changed color-scheme 2 "$WORK/monitor.txt")"
[ "$n" -ge 1 ] || fail "no SettingChanged color-scheme uint32 2 in monitor log"
ok "SettingChanged color-scheme uint32 2 emitted"

# Check 7: reduced motion flips to 1 and signals; color-scheme must not signal again.
theme org.skewlinux.Theme1.SetMotion off >/dev/null 2>&1 || fail "SetMotion off"
seen=no
for _ in 1 2 3 4 5 6 7 8; do
  out="$(portal org.freedesktop.impl.portal.Settings.Read org.freedesktop.appearance reduced-motion 2>&1)" || true
  case "$out" in *"uint32 1"*) seen=yes; break ;; esac
  sleep 0.5
done
[ "$seen" = yes ] || fail "reduced-motion did not become 1 within 4 s: $out"
ok "Read reduced-motion is 1 after SetMotion off"
for _ in 1 2 3 4 5 6 7 8; do
  [ "$(changed reduced-motion 1 "$WORK/monitor.txt")" -ge 1 ] && break
  sleep 0.5
done
rm_n="$(changed reduced-motion 1 "$WORK/monitor.txt")"
[ "$rm_n" -ge 1 ] || fail "no SettingChanged reduced-motion uint32 1 in monitor log"
ok "SettingChanged reduced-motion uint32 1 emitted"
sleep 2
cs_n="$(grep -c 'member=SettingChanged' "$WORK/monitor.txt" || true)"
cs_color="$(awk '/^signal time=/{if (b ~ /member=SettingChanged/ && index(b, "\"color-scheme\"")) n++; b=""} {b=b"\n"$0} END{if (b ~ /member=SettingChanged/ && index(b, "\"color-scheme\"")) n++; print n+0}' "$WORK/monitor.txt")"
[ "$cs_color" -eq 1 ] || fail "color-scheme SettingChanged count is $cs_color, expected exactly 1"
ok "color-scheme SettingChanged emitted exactly once (total SettingChanged: $cs_n)"
kill "$mon" 2>/dev/null || true
EOS
export WORK="$work"
env -i PATH="$PATH" HOME="$work/home" XDG_CONFIG_HOME="$work/home/.config" WORK="$work" \
  dbus-run-session --config-file="$work/bus.conf" -- bash "$work/run.sh" >"$work/out.txt" 2>&1 &&
  status=0 || status=$?
grep -v -e "fd limit" -e "Activating service" -e "Successfully activated" -e "serving org" \
  -e "bus went away" -e "became a monitor" -e "monitor closed" -e "Monitoring connection" "$work/out.txt" || true
[ "$status" -eq 0 ] || { echo "portal-dbus-test: FAIL (see output above)"; exit "$status"; }

# The service must not outlive its bus (it pings every 10 s).
sleep 11
if pgrep -f "$PWD/target/debug/skew-themed serve" >/dev/null; then
  echo "FAIL: skew-themed serve outlived the session bus"
  exit 1
fi
echo "ok   service exited with the bus"
echo "portal-dbus-test: PASS"
