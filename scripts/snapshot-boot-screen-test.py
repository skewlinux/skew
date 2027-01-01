#!/usr/bin/env python3
"""Exercise GRUB-menu polling across QEMU firmware and guest video modes."""
import importlib.util
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from PIL import Image

script = Path(__file__).resolve().parents[1] / "distro/iso/snapshot-boot-test.py"
spec = importlib.util.spec_from_file_location("snapshot_boot_test", script)
snapshot_boot = importlib.util.module_from_spec(spec)
spec.loader.exec_module(snapshot_boot)


class BootScreenTest(unittest.TestCase):
    def test_waits_through_initial_640_by_480_frame(self):
        # CI run 53120280382 provided this size before GRUB appeared.
        frames = iter([Image.new("RGB", (640, 480)), Image.new("RGB", (1280, 800), (0, 0, 200))])
        with patch.object(snapshot_boot.time, "sleep"):
            self.assertTrue(snapshot_boot.wait_for_grub(SimpleNamespace(screen=lambda: next(frames))))

    def test_recognizes_menu_at_different_resolutions(self):
        for width, height in ((640, 480), (800, 600), (1280, 800)):
            with self.subTest(width=width, height=height):
                menu = Image.new("RGB", (width, height))
                menu.putpixel((width // 2, height * 3 // 8), (0, 0, 200))
                self.assertTrue(snapshot_boot.wait_for_grub(SimpleNamespace(screen=lambda: menu), timeout=0.1))


if __name__ == "__main__":
    sys.exit(unittest.main())
