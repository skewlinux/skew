#!/usr/bin/env python3
"""Install Skew Linux from the live ISO onto a blank disk in QEMU and check it.

Run through distro/iso/install-test.sh (see there for options and requirements).

How the installer is driven: Calamares has no unattended mode, and a test-only
settings.conf would not exercise the shipped one, so the real GUI is clicked
through with QEMU input events (usb-tablet, absolute pointer) at fixed
positions on the 1280x800 screen, after maximising the window. A step waits
until the screen stops changing. The live system is booted with the ISO's own
kernel and initrd plus console=ttyS0, so a root-capable shell is available on
the serial port to start `skew-install` and follow its log. The coordinates
depend on the shipped Calamares pages: look at the screenshots when a step fails.
"""
import argparse, json, os, re, shutil, socket, struct, subprocess, sys, time
from pathlib import Path

from PIL import Image, ImageChops

HERE = Path(__file__).resolve().parent
USER, PASSWORD, HOST = "tester", "skewtest123", "skew-test"
results = []


def log(msg):
    print(time.strftime("[%H:%M:%S] ") + msg, flush=True)


def check(name, ok, detail=""):
    results.append((name, bool(ok)))
    log(f"{'PASS' if ok else 'FAIL'}: {name}" + (f" ({detail})" if detail else ""))
    return bool(ok)


class Fail(Exception):
    pass


def require(name, ok, detail=""):
    if not check(name, ok, detail):
        raise Fail(name)


class VM:
    """One QEMU process with its QMP and serial sockets."""

    def __init__(self, out, name, args, firmware):
        self.out, self.name = out, name
        self.shots = 0
        qmp, ser = out / f"{name}-qmp.sock", out / f"{name}-serial.sock"
        for p in (qmp, ser):
            p.unlink(missing_ok=True)
        cmd = ["qemu-system-x86_64", "-machine", "q35,accel=tcg", "-cpu", "Nehalem",
               "-m", "4096", "-smp", str(min(4, os.cpu_count() or 2)),
               "-device", "virtio-vga", "-device", "qemu-xhci", "-device", "usb-tablet",
               "-netdev", "user,id=n0", "-device", "virtio-net-pci,netdev=n0",
               "-display", "none", "-no-reboot",
               "-qmp", f"unix:{qmp},server=on,wait=off",
               "-chardev", f"socket,id=s0,path={ser},server=on,wait=off,logfile={out / (name + '-serial.log')}",
               "-serial", "chardev:s0"]
        if firmware == "uefi":
            code, variables = find_ovmf()
            nvram = out / "OVMF_VARS.fd"
            if not nvram.exists():
                shutil.copy(variables, nvram)
            cmd += ["-drive", f"if=pflash,format=raw,readonly=on,file={code}",
                    "-drive", f"if=pflash,format=raw,file={nvram}"]
        self.proc = subprocess.Popen(cmd + args, stdout=open(out / f"{name}-qemu.log", "w"),
                                     stderr=subprocess.STDOUT)
        self.qmp = self._connect(qmp)
        self.qmp_file = self.qmp.makefile("r")
        self.qmp_file.readline()
        self.cmd("qmp_capabilities")
        self.serial = self._connect(ser)
        self.serial.settimeout(1)
        self.buf = ""

    def _connect(self, path):
        for _ in range(60):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.settimeout(120)
                s.connect(str(path))
                return s
            except OSError:
                s.close()
                if self.proc.poll() is not None:
                    raise Fail(f"QEMU exited; see {self.name}-qemu.log")
                time.sleep(1)
        raise Fail("QEMU sockets never appeared")

    def cmd(self, execute, **arguments):
        self.qmp.sendall((json.dumps({"execute": execute, "arguments": arguments}) + "\n").encode())
        while True:
            reply = json.loads(self.qmp_file.readline())
            if "return" in reply:
                return reply["return"]
            if "error" in reply:
                raise Fail(f"QMP {execute}: {reply['error']}")

    # --- screen -----------------------------------------------------------
    def shot(self, label):
        self.shots += 1
        png = self.out / f"{self.name}-{self.shots:03d}-{label}.png"
        self.cmd("screendump", filename=str(png), format="png")
        return png

    def screen(self):
        tmp = self.out / f"{self.name}-now.png"
        self.cmd("screendump", filename=str(tmp), format="png")
        return Image.open(tmp).convert("RGB")

    def settle(self, minimum=6, timeout=180):
        """Wait until the screen (above the panel and its clock) stops changing."""
        time.sleep(minimum)
        end = time.time() + timeout
        last = self.screen()
        while time.time() < end:
            time.sleep(6)
            now = self.screen()
            box = (0, 0, now.width, int(now.height * 0.92))
            if now.size == last.size and ImageChops.difference(now.crop(box), last.crop(box)).getbbox() is None:
                return
            last = now

    # --- input ------------------------------------------------------------
    def click(self, x, y, wait=True):
        events = [{"type": "abs", "data": {"axis": a, "value": v * 32767 // m}}
                  for a, v, m in (("x", x, 1280), ("y", y, 800))]
        self.cmd("input-send-event", events=events)
        time.sleep(1)
        # A quick click, like a person's: Qt drop-downs treat a release that
        # comes more than ~400 ms after the list opened as the end of a
        # press-drag-release and close the list again (seen in the VM, where
        # the list opens ~0.4 s after the press).
        self.cmd("input-send-event", events=[{"type": "btn", "data": {"down": True, "button": "left"}}])
        time.sleep(0.05)
        self.cmd("input-send-event", events=[{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.5)
        if wait:
            self.settle()

    def key(self, *keys):
        self.cmd("send-key", keys=[{"type": "qcode", "data": k} for k in keys])
        time.sleep(0.5)

    def type(self, text):
        names = {" ": "spc", "-": "minus", "/": "slash", ".": "dot", "\n": "ret"}
        for ch in text:
            self.key("shift", ch.lower()) if ch.isupper() else self.key(names.get(ch, ch))

    # --- serial -----------------------------------------------------------
    def read(self, seconds):
        end = time.time() + seconds
        while time.time() < end:
            try:
                data = self.serial.recv(65536)
                if not data:
                    break
                self.buf += data.decode(errors="replace")
            except TimeoutError:
                pass

    def expect(self, pattern, timeout):
        end = time.time() + timeout
        while True:
            m = re.search(pattern, self.buf)
            if m:
                self.buf = self.buf[m.end():]
                return m
            if time.time() > end or self.proc.poll() is not None:
                return None
            self.read(1)

    def send(self, line):
        self.serial.sendall((line + "\r").encode())

    def login(self, user, password, timeout=900):
        require(f"{self.name}: serial login prompt", self.expect(r"login: ", timeout))
        self.send(user)
        require(f"{self.name}: password prompt", self.expect(r"Password:", 120))
        self.send(password)
        require(f"{self.name}: shell", self.expect(r"\$ ", 180))
        self.quiet()

    def quiet(self):
        """No echo and no prompt, so that run() returns only a command's output."""
        self.run("stty -echo cols 500; bind 'set enable-bracketed-paste off'; export PS1= PS2= SYSTEMD_COLORS=0 PAGER=cat")

    def run(self, command, timeout=180):
        """Run a shell command on the serial console; return (status, output)."""
        self.buf = ""
        # One line: sudo (use_pty) forwards and swallows input typed ahead.
        self.send(f"{command}; echo __END__$?")
        m = self.expect(r"__END__(\d+)", timeout)
        if not m:
            raise Fail(f"serial command timed out: {command}")
        out = m.string[:m.start()]
        return int(m.group(1)), re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]|\r", "", out)

    def stop(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                self.proc.kill()


def find_ovmf():
    for code, variables in (("/usr/share/OVMF/OVMF_CODE_4M.fd", "/usr/share/OVMF/OVMF_VARS_4M.fd"),
                            ("/usr/share/OVMF/OVMF_CODE.fd", "/usr/share/OVMF/OVMF_VARS.fd")):
        if Path(code).exists() and Path(variables).exists():
            return code, variables
    raise Fail("OVMF firmware not found (install the ovmf package)")


# --------------------------------------------------------------------------
def install(a, out, disk):
    boot = out / "live-boot"
    boot.mkdir(exist_ok=True)
    for f in ("vmlinuz", "initrd.img"):
        subprocess.run(["xorriso", "-osirrox", "on", "-indev", str(a.iso), "-extract", f"/live/{f}",
                        str(boot / f)], check=True, capture_output=True)
    vm = VM(out, "live", [
        "-cdrom", str(a.iso), "-drive", f"file={disk},format=raw,if=virtio",
        "-kernel", str(boot / "vmlinuz"), "-initrd", str(boot / "initrd.img"),
        "-append", "boot=live components username=skew hostname=skew console=tty0 console=ttyS0,115200",
    ], a.firmware)
    try:
        vm.login("skew", "live")
        # The serial shell is not the graphical session: point it at the compositor.
        for _ in range(60):
            if vm.run("test -S /run/user/1000/wayland-1 && pgrep -x skew-shell")[0] == 0:
                break
            time.sleep(10)
        else:
            require("live: Skew desktop session is running", False)
        vm.settle(20)
        vm.run("export WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR=/run/user/1000 XDG_SESSION_TYPE=wayland")
        vm.run("setsid -f skew-install -d </dev/null >/tmp/calamares.log 2>&1")
        # Ask the compositor for the installer window rather than looking for
        # its colours (the installer follows Forma's dark theme).
        def installer_size():
            rc, text = vm.run(
                "SKEW_SOCKET=$(ls /run/user/1000/skew-*.sock | head -1) skew-compositor msg state | "
                "python3 -c \"import json,sys; d=json.load(sys.stdin); "
                "r=[w['actual'] for ws in d['workspaces'] for w in ws['windows'] "
                "if 'Installer' in (w.get('title') or '') and w.get('actual')]; "
                "print('SIZE', *(r[0]['w'], r[0]['h']) if r else (0, 0))\"")
            for line in text.splitlines():
                if line.startswith("SIZE "):
                    return tuple(int(v) for v in line.split()[1:3])
            return (0, 0)
        for _ in range(60):
            time.sleep(5)
            if installer_size()[0] > 0:
                break
        vm.settle()
        vm.shot("welcome")
        require("live: installer window opens", installer_size()[0] > 0, "see /tmp/calamares.log on the live system")
        # Maximise through the compositor, not the title bar button: where
        # the button is depends on the size the window opened at.
        vm.run("SKEW_SOCKET=$(ls /run/user/1000/skew-*.sock | head -1) skew-compositor msg toggle-maximize")
        vm.settle()
        require("live: installer maximised", installer_size()[0] >= 1200)
        # Positions on the maximised 1280x800 installer with the Forma
        # stylesheet (measured on ISO d79f10f; the padding moved them).
        NEXT = (1127, 710)
        vm.click(*NEXT)                          # welcome
        vm.click(*NEXT)                          # location
        vm.click(*NEXT)                          # keyboard
        vm.click(195, 113)                       # erase disk
        # Always pick the file system by name, whatever partition.conf makes
        # the default: typing the first letter in the Qt list selects "ext4"
        # or "btrfs". The disk checks fail if the other one was installed.
        vm.click(515, 168)                       # file system list
        vm.key(a.fs[0])
        vm.key("ret")
        vm.settle()
        vm.shot("partitions")
        vm.click(*NEXT)

        def fill(x, y, text):
            vm.click(x, y, wait=False)
            time.sleep(2)
            vm.key("ctrl", "a")
            vm.type(text)
            time.sleep(2)

        fill(284, 99, USER)
        fill(284, 171, USER)
        fill(284, 243, HOST)
        fill(284, 315, PASSWORD)
        fill(490, 315, PASSWORD)
        vm.settle()
        vm.shot("users")
        vm.click(*NEXT)
        vm.click(216, 92)                        # shortcuts: Omarchy
        vm.shot("shortcuts")
        vm.click(*NEXT)
        vm.click(216, 119)                       # browser: none
        vm.shot("browser")
        vm.click(*NEXT)
        vm.shot("gaming")
        vm.click(*NEXT)                          # gaming: keep the offline default (none)
        vm.shot("summary")
        vm.click(*NEXT)                          # Install
        vm.key("ret")                            # confirm: "Install Now" is the default
        vm.settle()
        vm.shot("installing")

        started, job = time.time(), None
        while True:
            time.sleep(30)
            _, text = vm.run("grep -E 'Starting job|ERROR: Installation failed| - (message|details):' "
                             "/tmp/calamares.log | tail -n 6; grep -c 'Starting job \"Unmounting' /tmp/calamares.log; "
                             "grep -c calamares-root /proc/mounts", timeout=300)
            lines = text.strip().splitlines()
            numbers = re.findall(r"\( *(\d+) / (\d+) *\)", text)
            if numbers and numbers[-1] != job:
                job = numbers[-1]
                log("installing: job %s of %s" % job)
            if "Installation failed" in text:
                vm.shot("failed")
                vm.run("cp /tmp/calamares.log /tmp/c.log")
                # The last jobs before the failure, and any Python traceback
                # (a failing Python module only says "Bad main script file").
                _, tail = vm.run("grep -vE '^$' /tmp/c.log | grep -B30 -m1 'Installation failed'; "
                                 "grep -n -i -B25 -A8 'traceback\\|python error\\|CalledProcessError' /tmp/c.log | head -150; "
                                 "echo '--- file systems:'; grep -n -iE 'mkfs|btrfs|create file ?system|fstype|subvol' /tmp/c.log | head -80",
                                 timeout=300)
                (out / "calamares-failure.log").write_text(tail)
                log(tail[-3000:])
                require("install: Calamares finishes", False, "see calamares-failure.log")
            if len(lines) >= 2 and lines[-2].strip() not in ("", "0") and lines[-1].strip() == "0":
                break
            if job is None and time.time() - started > 300:
                vm.shot("no-job")
                _, tail = vm.run("tail -40 /tmp/calamares.log")
                log(tail[-2500:])
                require("install: Calamares started a job", False)
            if time.time() - started > a.install_timeout:
                require("install: finishes within the time limit", False)
        vm.settle(15)
        vm.shot("finished")
        check("install: Calamares finishes", True, f"{int(time.time() - started)} s")
        _, text = vm.run("sudo cat /tmp/calamares.log", timeout=900)
        (out / "calamares.log").write_text(text)
        vm.send("sudo sync; sudo poweroff")
        try:
            vm.proc.wait(180)
        except subprocess.TimeoutExpired:
            # Known issue (handoff): the live system in this VM sometimes
            # does not finish powering off. Calamares has already unmounted
            # and synced every target file system, so stopping QEMU loses
            # nothing; the installed-system checks below are unaffected.
            log("note: live system still running 180 s after poweroff; stopping QEMU")
            try:
                vm.cmd("quit")
            except (OSError, ValueError, Fail):
                pass  # QEMU may close QMP before it answers
            vm.proc.wait(60)
    finally:
        vm.stop()


# --------------------------------------------------------------------------
def partitions(disk):
    """(offset, size) in bytes of each partition, from the MBR or GPT. The test
    does not rely on the host kernel creating /dev/loopNpM nodes."""
    with open(disk, "rb") as f:
        mbr = f.read(512)
        entries = [struct.unpack_from("<4xB3xII", mbr, 446 + 16 * i) for i in range(4)]
        if entries[0][0] != 0xEE:
            return [(start * 512, size * 512) for kind, start, size in entries if kind and size]
        f.seek(512)
        table, count, width = struct.unpack_from("<72xQII", f.read(512))
        f.seek(table * 512)
        found = []
        for _ in range(count):
            entry = f.read(width)
            if any(entry[:16]):
                first, last = struct.unpack_from("<QQ", entry, 32)
                found.append((first * 512, (last - first + 1) * 512))
        return found


class Mounted:
    """The installed root from the raw disk image, read-only, through a loop device."""

    def __init__(self, disk, out, fs):
        self.disk, self.mnt, self.fs = disk, out / "mnt", fs

    def __enter__(self):
        self.mounts, self.loops = [], []
        try:
            found = {}
            for offset, size in partitions(self.disk):
                dev = subprocess.run(["losetup", "-f", "--show", "-o", str(offset), "--sizelimit", str(size),
                                      str(self.disk)], check=True, capture_output=True, text=True).stdout.strip()
                self.loops.append(dev)
                kind = subprocess.run(["blkid", "-p", "-o", "value", "-s", "TYPE", dev],
                                      capture_output=True, text=True).stdout.strip()
                found.setdefault(kind, dev)
            if self.fs not in found:
                raise Fail(f"no {self.fs} partition on the disk: {sorted(found)}")
            self.root_dev = found[self.fs]
            opts = "ro,subvol=@" if self.fs == "btrfs" else "ro"
            self.mount(self.root_dev, self.mnt, opts)
            return self
        except BaseException:
            self.__exit__()
            raise

    def mount(self, dev, where, opts):
        where.mkdir(exist_ok=True)
        subprocess.run(["mount", "-o", opts, dev, str(where)], check=True)
        self.mounts.append(where)

    def __exit__(self, *_):
        for where in reversed(self.mounts):
            subprocess.run(["umount", str(where)], check=False)
        for dev in self.loops:
            subprocess.run(["losetup", "-d", dev], check=False)


def read(path):
    try:
        return path.read_text()
    except OSError:
        return ""


def verify_disk(a, out, disk):
    with Mounted(disk, out, a.fs) as m:
        r = m.mnt
        greetd = read(r / "etc/greetd/config.toml")
        (out / "installed-greetd.toml").write_text(greetd)
        check("disk: greetd greeter command is absolute",
              re.search(r'command\s*=\s*"/usr/sbin/agreety --cmd /usr/bin/skew-session"', greetd))
        check("disk: no autologin session", "initial_session" not in greetd)
        groups = {l.split(":")[0] for l in read(r / "etc/group").splitlines()
                  if USER in l.split(":")[-1].split(",")}
        check("disk: tester in sudo and render", {"sudo", "render"} <= groups, ",".join(sorted(groups)))
        check("disk: hostname", read(r / "etc/hostname").strip() == HOST, read(r / "etc/hostname").strip())
        check("disk: os-release is Skew", "Skew" in read(r / "usr/lib/os-release"))
        status = read(r / "var/lib/dpkg/status")
        installed = {re.search(r"^Package: (.*)", b, re.M).group(1) for b in status.split("\n\n")
                     if re.search(r"^Status: .* installed$", b, re.M)}
        left = installed & {"live-boot", "live-config", "live-config-systemd", "skew-installer", "calamares"}
        check("disk: live and installer packages removed", not left, ",".join(sorted(left)))
        check("disk: chromium not installed (browser none)", "chromium" not in installed)
        check("disk: desktop packages installed", {"skew-session", "skew-compositor", "greetd"} <= installed)
        check("disk: update and Studio tools installed",
              {"skew-apt-config", "skew-settingsd", "skew-shell", "skew-themed",
               "skew-cli", "packagekit", "ca-certificates"} <= installed)
        apt = Path(__file__).resolve().parents[1] / "apt"
        for relative in ("etc/apt/sources.list.d/skew.sources",
                         "usr/share/keyrings/skew-archive-keyring.asc"):
            expected = (apt / Path(relative).name).read_bytes()
            check(f"disk: {relative} matches the release",
                  (r / relative).is_file() and (r / relative).read_bytes() == expected)
        grub = "grub-pc" if a.firmware == "bios" else "grub-efi-amd64"
        check(f"disk: {grub} installed", grub in installed)
        check("disk: no live user", not re.search(r"^skew:", read(r / "etc/passwd"), re.M))
        if a.fs == "btrfs":
            subvols = subprocess.run(["btrfs", "subvolume", "list", str(r)],
                                     capture_output=True, text=True).stdout
            (out / "subvolumes.txt").write_text(subvols)
            names = set(re.findall(r" path (\S+)", subvols))
            check("disk: subvolumes @ @home @snapshots @var_log",
                  {"@", "@home", "@snapshots", "@var_log"} <= names, " ".join(sorted(names)))
            check("disk: snapper root config", (r / "etc/snapper/configs/root").is_file())
            top = out / "mnt-top"
            m.mount(m.root_dev, top, "ro,subvolid=5")
            info = read(top / "@snapshots/1/info.xml")
            check("disk: 'fresh install' snapshot", "fresh install" in info)
            # Taken last, it is a finished system: its initramfs has
            # overlayroot, so the GRUB snapshot menu (D-028) lists it.
            grubcfg = read(r / "boot/grub/grub.cfg")
            check("disk: GRUB menu lists the 'fresh install' snapshot",
                  "submenu 'Skew snapshots'" in grubcfg and "@snapshots/1/snapshot" in grubcfg)
            snap_src = read(top / "@snapshots/1/snapshot/etc/apt/sources.list")
            check("disk: snapshot has the final APT sources",
                  snap_src != "" and snap_src == read(r / "etc/apt/sources.list"))
        # ~ lives in @home on Btrfs.
        if a.fs == "btrfs":
            m.mount(m.root_dev, out / "mnt-home", "ro,subvol=@home")
            home = out / "mnt-home" / USER
        else:
            home = r / "home" / USER
        toml = read(home / ".config/skew/compositor.toml")
        check("disk: shortcut preset omarchy", re.search(r'preset\s*=\s*"omarchy"', toml))


def boot_installed(a, out, disk, name):
    # The installed system is not modified for the test: the SMBIOS credential
    # makes systemd-getty-generator add a serial getty, also after a rollback.
    return VM(out, name, ["-drive", f"file={disk},format=raw,if=virtio", "-boot", "order=c",
                          "-smbios", "type=11,value=io.systemd.credential:getty.ttys.serial=ttyS0"], a.firmware)


def greeter_login(vm):
    """Log in at agreety on the graphical console and wait for the desktop."""
    require(f"{vm.name}: boots to a serial login (system is up)", vm.expect(r"login: ", 900))
    vm.settle(30)
    vm.shot("greeter")
    vm.type(USER + "\n")
    vm.settle(8)
    vm.type(PASSWORD + "\n")
    desktop = False
    for _ in range(40):
        time.sleep(15)
        png = vm.shot("session")
        verdict = subprocess.run([sys.executable, str(HERE / "analyze-screen.py"), str(png)],
                                 capture_output=True, text=True).stdout.strip()
        if verdict == "desktop":
            desktop = True
            break
        png.unlink()
    vm.settle(10)
    vm.shot("desktop" if desktop else "no-desktop")
    check(f"{vm.name}: greeter login reaches the Skew desktop", desktop)


def serial_login(vm):
    vm.send("")          # make getty print its prompt again
    vm.expect(r"login: ", 60)
    vm.send(USER)
    require(f"{vm.name}: password prompt", vm.expect(r"Password:", 120))
    vm.send(PASSWORD)
    require(f"{vm.name}: tester serial shell", vm.expect(r"\$ ", 180))
    vm.quiet()
    vm.run(f"echo {PASSWORD} | sudo -S -p '' true")


def facts(vm):
    _, text = vm.run(f"echo {PASSWORD} | sudo -S -p '' btrfs inspect-internal rootid /; findmnt -n -o SOURCE /; "
                     f"echo {PASSWORD} | sudo -S -p '' snapper --no-dbus -c root list; "
                     "ls /etc/skew-test-marker 2>/dev/null; systemctl is-system-running; systemctl --failed --no-legend")
    log(f"{vm.name} state:\n{text.strip()}")
    return text


def boot_checks(a, out, disk):
    vm = boot_installed(a, out, disk, "installed")
    try:
        greeter_login(vm)
        serial_login(vm)
        _, text = vm.run("systemctl --failed --no-legend; pgrep -a skew")
        log("installed system:\n" + text.strip())
        check("installed: skew-compositor and skew-shell running",
              "skew-compositor" in text and "skew-shell" in text)
        if a.fs == "btrfs" and a.rollback:
            vm.run(f"echo {PASSWORD} | sudo -S -p '' touch /etc/skew-test-marker")
            before = facts(vm)
            status, text = vm.run(f"echo {PASSWORD} | sudo -S -p '' skew-rollback 1", timeout=600)
            log(text.strip())
            require("rollback: skew-rollback 1 succeeds", status == 0)
            vm.send(f"echo {PASSWORD} | sudo -S -p '' systemctl poweroff")
            vm.proc.wait(600)
            vm.stop()
            vm = boot_installed(a, out, disk, "rolledback")
            greeter_login(vm)
            serial_login(vm)
            after = facts(vm)
            first = lambda t: re.search(r"^\s*(\d+)\s*$", t, re.M).group(1)
            check("rollback: root subvolume changed after reboot", first(before) != first(after),
                  f"{first(before)} -> {first(after)}")
            check("rollback: file made after the snapshot is gone",
                  "\n/etc/skew-test-marker" in before and "\n/etc/skew-test-marker" not in after)
            check("rollback: root is still subvolume @", "[/@]" in after)
        vm.send(f"echo {PASSWORD} | sudo -S -p '' systemctl poweroff")
        vm.proc.wait(600)
    finally:
        vm.stop()


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("iso", type=Path)
    p.add_argument("--fs", choices=["ext4", "btrfs"], default="ext4")
    p.add_argument("--firmware", choices=["bios", "uefi"], default="bios")
    p.add_argument("--rollback", action="store_true", help="with --fs btrfs: also test skew-rollback")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--from-disk", action="store_true", help="skip installing; check the disk left in --out")
    p.add_argument("--install-timeout", type=int, default=3600)
    a = p.parse_args()
    out = a.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    disk = out / "disk.raw"
    start = time.time()
    try:
        if not a.from_disk:
            for f in list(out.glob("*.png")) + [out / "OVMF_VARS.fd", disk]:
                f.unlink(missing_ok=True)
            with open(disk, "wb") as f:
                f.truncate(25 * 1024 ** 3)
            install(a, out, disk)
        verify_disk(a, out, disk)
        boot_checks(a, out, disk)
    except (Fail, subprocess.SubprocessError) as e:
        log(f"stopped: {e}")
        results.append(("run completed", False))
    failed = [n for n, ok in results if not ok]
    log(f"{len(results) - len(failed)} passed, {len(failed)} failed in {int(time.time() - start)} s "
        f"({a.firmware}, {a.fs}); screenshots in {out}")
    print("FAIL" if failed or not results else "PASS")
    sys.exit(1 if failed or not results else 0)


if __name__ == "__main__":
    main()
