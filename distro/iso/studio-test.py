#!/usr/bin/env python3
"""M8 on an installed Debian 13 system: the `skew` CLI and Skew Studio (D-024, D-027).

Usage (as root): distro/iso/studio-test.py DISK --out DIR [--firmware uefi|bios]

DISK is an install left by install-test.sh (for example
target/install-test/uefi-btrfs/disk.raw); it is copied into DIR first, so the
original stays as it was. Up to now the CLI and Studio had only run in the
build chroot and nested under Xvfb. Steps, as the installed user:
  1. log in at the greeter, so a real Skew session is running;
  2. the CLI: init, status --json, an untrusted project's services refused,
     trust by hash, export and restore (restored copy never trusted),
     toolchains list;
  3. Studio: started in the session (compositor IPC `spawn`) on the project,
     its window must be mapped with app_id skew-studio and stay up.
Podman is only recommended by skew-cli and the ISO installs no recommends, so
`podman: false` is expected; services are checked only up to the trust gate.
"""
import argparse
import importlib.util
import json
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

# printf format, one line: vm.run() sends a single line to the serial shell.
PROJECT_TOML_SERVICE = r'\n[[services]]\nname = "web"\nimage = "docker.io/library/busybox:latest"\nports = ["8080:80"]\n'
# The session's environment for commands typed on the serial console.
SESSION = ("export XDG_RUNTIME_DIR=/run/user/$(id -u); "
           "export SKEW_SOCKET=$(ls $XDG_RUNTIME_DIR/skew-*.sock | head -1)")


def status_json(vm, path):
    code, out = vm.run(f"skew status --json {path}")
    try:
        return code, json.loads(out.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return code, {"_raw": out}


def cli_checks(vm):
    code, out = vm.run("command -v skew skew-studio; dpkg-query -W skew-cli skew-shell")
    log(out.strip())
    require("cli: skew and skew-studio installed", code == 0 and "/skew\n" in out + "\n")

    vm.run("rm -rf ~/m8 ~/m8-restored ~/m8.tar.gz")
    code, out = vm.run("skew init ~/m8 --name m8 --toolchain python")
    check("cli: skew init creates the project", code == 0, out.strip())
    # init serializes an empty array. TOML forbids adding [[services]]
    # while that key is still defined.
    vm.run(r"sed -i '/^services = \[\]$/d' ~/m8/.skew/project.toml")
    vm.run(f"printf '{PROJECT_TOML_SERVICE}' >> ~/m8/.skew/project.toml")
    code, st = status_json(vm, "~/m8")
    log(f"status --json: {st}")
    require("cli: status --json parses, project untrusted", code == 0 and st.get("trust") == "untrusted")
    check("cli: status lists the service on 127.0.0.1",
          [s.get("name") for s in st.get("services", [])] == ["web"]
          and any("127.0.0.1" in p for p in st["services"][0].get("ports", [])))
    check("cli: podman reported absent (recommends off)", st.get("podman") is False)
    py = [t for t in st.get("toolchains", []) if t.get("name") == "python"]
    has_python = vm.run("command -v python3")[0] == 0
    check("cli: python toolchain state matches the system",
          bool(py) and py[0].get("installed") is has_python, f"{py}, python3 present: {has_python}")

    code, out = vm.run("skew services up ~/m8")
    check("cli: services up refused for an untrusted project", code != 0 and "not trusted" in out, out.strip())

    code, out = vm.run(f"skew trust ~/m8 --sha256 {st.get('sha256', 'none')}")
    check("cli: trust by hash", code == 0, out.strip())
    code, st2 = status_json(vm, "~/m8")
    check("cli: project now trusted", st2.get("trust") == "trusted")
    vm.run("echo '# edited' >> ~/m8/.skew/project.toml")
    _, st3 = status_json(vm, "~/m8")
    check("cli: editing project.toml voids trust", st3.get("trust") == "changed")
    vm.run(f"skew trust ~/m8 --sha256 {st3.get('sha256', 'none')}")

    vm.run("mkdir -p ~/m8/src ~/m8/target && echo hi > ~/m8/src/a.txt && echo junk > ~/m8/target/big")
    code, out = vm.run("skew export ~/m8 -o ~/m8.tar.gz && tar tzf ~/m8.tar.gz")
    log(out.strip())
    check("cli: export writes the archive, without target/",
          code == 0 and "src/a.txt" in out and "target/big" not in out)
    code, out = vm.run("skew restore ~/m8.tar.gz ~/m8-restored && cat ~/m8-restored/src/a.txt")
    check("cli: restore round trip", code == 0 and "hi" in out, out.strip())
    _, st4 = status_json(vm, "~/m8-restored")
    check("cli: restored copy is not trusted", st4.get("trust") == "untrusted")

    code, out = vm.run("skew toolchains list ~/m8")
    check("cli: toolchains list", code == 0 and "python" in out, out.strip())


def studio_checks(vm):
    vm.run(SESSION)
    code, out = vm.run("skew-compositor msg spawn 'skew-studio /home/tester/m8'")
    check("studio: spawned through the compositor", code == 0, out.strip())
    seen = ""
    for _ in range(40):
        time.sleep(5)
        _, seen = vm.run("skew-compositor msg state")
        if "skew-studio" in seen:
            break
    log("compositor state:\n" + seen.strip())
    check("studio: window mapped with app_id skew-studio", "skew-studio" in seen)
    vm.settle(10)
    vm.shot("studio")
    time.sleep(20)
    code, out = vm.run("pgrep -a skew-studio")
    check("studio: still running after 20 s", code == 0, out.strip())
    _, out = vm.run("journalctl --user -b --no-pager -o cat | grep -i -E 'skew-studio|qml' | tail -20")
    log("studio journal:\n" + out.strip())
    check("studio: no QML errors in the journal", "qml:" not in out.lower() and ".qml:" not in out)
    vm.run("skew-compositor msg toggle-maximize")
    vm.settle(10)
    vm.shot("studio-maximized")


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
    vm = None
    try:
        vm = it.boot_installed(a, a.out, disk, "studio")
        it.greeter_login(vm)
        it.serial_login(vm)
        cli_checks(vm)
        studio_checks(vm)
    except Fail as e:
        log(f"stopped: {e}")
    finally:
        if vm:
            vm.stop()
    failed = [n for n, ok in it.results if not ok]
    log(f"{len(it.results) - len(failed)}/{len(it.results)} checks passed in {int(time.time() - t0)} s")
    if failed or not it.results:
        log("FAIL: " + ", ".join(failed))
        return 1
    log("PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
