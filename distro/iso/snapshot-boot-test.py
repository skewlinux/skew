#!/usr/bin/env python3
"""Boot a snapshot from GRUB's "Skew snapshots" menu (D-028) on an installed disk.

Usage (as root): distro/iso/snapshot-boot-test.py DISK --out DIR [--firmware uefi|bios]

DISK is a Btrfs install left by install-test.sh (for example
target/install-test/uefi-btrfs/disk.raw); it is copied into DIR first, so the
original stays as it was. Steps:
  1. normal boot: mark /etc, take a snapshot, mark /etc again, wait for the
     menu to be regenerated;
  2. boot that snapshot through the GRUB menu (keys, as a person would): the
     root must be the snapshot under overlayroot, the second mark absent,
     the desktop must come up, a file saved in ~ must stay;
  3. normal boot again: back on @, both marks there, the file in ~ kept.
"""
import argparse
import importlib.util
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("install_test", HERE / "install-test.py")
it = importlib.util.module_from_spec(spec)
spec.loader.exec_module(it)
check, require, log, Fail = it.check, it.require, it.log, it.Fail
SUDO = f"echo {it.PASSWORD} | sudo -S -p ''"


def wait_for_grub(vm, timeout=300):
    """Return once GRUB's menu is on screen (the blue box of the Debian theme)."""
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        frame = vm.screen()
        # Firmware starts at 640x480 and GRUB can change the video mode. Keep
        # the same relative probe as (640, 300) on a 1280x800 frame.
        r, g, b = frame.getpixel((frame.width // 2, frame.height * 3 // 8))[:3]
        if b > 120 and r < 60 and g < 60:
            return True
        time.sleep(0.5)
    return False


def main():
    p = argparse.ArgumentParser()
    p.add_argument("disk", type=Path)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--firmware", choices=["bios", "uefi"], default="uefi")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    disk = a.out / "disk.raw"
    subprocess.run(["cp", "--sparse=always", str(a.disk), str(disk)], check=True)
    vars_src = a.disk.parent / "OVMF_VARS.fd"
    if a.firmware == "uefi" and vars_src.exists():
        shutil.copy(vars_src, a.out / "OVMF_VARS.fd")
    t0 = time.time()
    try:
        # 1. Normal boot: a snapshot between two marks.
        vm = it.boot_installed(a, a.out, disk, "normal")
        try:
            require("normal: boots to a serial login", vm.expect(r"login: ", 900))
            it.serial_login(vm)
            vm.run(f"{SUDO} touch /etc/skew-mark-before")
            status, text = vm.run(f"{SUDO} snapper -c root create --print-number --description 'boot test'")
            require("normal: snapper create", status == 0, text)
            snap = re.search(r"^(\d+)\s*$", text, re.M).group(1)
            vm.run(f"{SUDO} touch /etc/skew-mark-after")
            # skew-snapshot-menu.path regenerates grub.cfg ~20 s after a change.
            # A generated grub.cfg can be readable only by root. Distinguish
            # grep's "not found yet" from an unreadable or missing file.
            listed = False
            for _ in range(40):
                time.sleep(15)
                status, detail = vm.run(
                    f"{SUDO} grep -Fq '@snapshots/{snap}/snapshot' /boot/grub/grub.cfg")
                if status == 0:
                    listed = True
                    break
                if status != 1:
                    log(f"GRUB configuration read failed ({status}): {detail}")
                    break
            if not listed:
                _, detail = vm.run(
                    "ls -l /boot/grub/grub.cfg; findmnt /.snapshots; "
                    "systemctl status --no-pager skew-snapshot-menu.path skew-snapshot-menu.service; "
                    f"{SUDO} journalctl -b --no-pager -u skew-snapshot-menu.service -n 40")
                log(detail)
            require(f"normal: GRUB menu lists the new snapshot {snap}", listed)
            vm.send(f"{SUDO} systemctl poweroff")
            vm.proc.wait(600)
        finally:
            vm.stop()

        # 2. Boot the snapshot from the menu: Skew GNU/Linux, Advanced options,
        #    Skew snapshots (third); newest snapshot first inside it.
        vm = it.boot_installed(a, a.out, disk, "snapshot")
        try:
            require("snapshot: GRUB menu on screen", wait_for_grub(vm))
            vm.key("down")
            vm.key("down")
            vm.shot("menu")
            vm.key("ret")
            time.sleep(2)
            vm.shot("submenu")
            vm.key("ret")
            it.greeter_login(vm)
            it.serial_login(vm)
            _, text = vm.run("cat /proc/cmdline; findmnt -n -o FSTYPE,SOURCE /; findmnt -n -o SOURCE /media/root-ro; "
                             "ls /etc/skew-mark-before /etc/skew-mark-after 2>&1; pgrep -a skew; "
                             "systemctl --failed --no-legend")
            log("booted snapshot:\n" + text.strip())
            check("snapshot: kernel booted the snapshot",
                  f"subvol=@snapshots/{snap}/snapshot" in text and "overlayroot=tmpfs" in text)
            check("snapshot: / is overlayroot's layer", re.search(r"^overlay\s", text, re.M) is not None)
            check("snapshot: state is from before the snapshot",
                  "skew-mark-before\n" in text
                  # GNU ls may quote the name: "cannot access '/etc/skew-mark-after': No such file".
                  and re.search(r"/etc/skew-mark-after'?: No such file", text) is not None)
            check("snapshot: skew-compositor and skew-shell running",
                  "skew-compositor" in text and "skew-shell" in text)
            vm.run("echo kept > ~/skew-saved-in-snapshot")
            vm.send(f"{SUDO} systemctl poweroff")
            vm.proc.wait(600)
        finally:
            vm.stop()

        # 3. Normal boot again (GRUB's default entry).
        vm = it.boot_installed(a, a.out, disk, "after")
        try:
            require("after: boots to a serial login", vm.expect(r"login: ", 900))
            it.serial_login(vm)
            _, text = vm.run("findmnt -n -o SOURCE /; ls /etc/skew-mark-before /etc/skew-mark-after; "
                             "cat ~/skew-saved-in-snapshot")
            log("normal boot after:\n" + text.strip())
            check("after: root is @ again", "[/@]" in text)
            check("after: both marks there (the snapshot boot changed nothing)",
                  "/etc/skew-mark-before" in text and "/etc/skew-mark-after" in text and "No such" not in text)
            check("after: file saved in ~ during the snapshot boot kept", "\nkept" in text)
            vm.send(f"{SUDO} systemctl poweroff")
            vm.proc.wait(600)
        finally:
            vm.stop()
    except Fail as e:
        log(f"stopped: {e}")
    passed = sum(ok for _, ok in it.results)
    failed = len(it.results) - passed
    log(f"{passed} passed, {failed} failed in {int(time.time() - t0)} s; screenshots in {a.out}")
    print("PASS" if failed == 0 and passed else "FAIL")
    return 0 if failed == 0 and passed else 1


if __name__ == "__main__":
    sys.exit(main())
