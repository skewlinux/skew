#!/usr/bin/env python3
"""Exercise the ISO's Calamares mount module without touching block devices.

Pass the path to main.py in the staged ISO override (or Debian's unpatched
module to reproduce the regression). This checks control flow, not guest I/O.
"""
import importlib.util
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch


MODULE = Path(sys.argv.pop(1)).resolve()


class MountTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.target = str(Path(temp.name) / "root")
        self.partition = {"device": "/dev/vda2", "mountPoint": "/", "fs": "btrfs"}
        self.storage = {"partitions": [self.partition], "firmwareType": "efi"}
        self.stock_mount = Mock(return_value=1)
        api = SimpleNamespace(
            utils=SimpleNamespace(gettext_path=lambda: "/missing", gettext_languages=lambda: [],
                                  mount=self.stock_mount, debug=Mock(), warning=Mock(), error=Mock(),
                                  host_env_process_output=Mock()),
            job=SimpleNamespace(configuration={"btrfsSubvolumes": [
                {"mountPoint": "/", "subvolume": "/@"},
                {"mountPoint": "/home", "subvolume": "/@home"},
            ]}),
            globalstorage=SimpleNamespace(value=self.storage.get, insert=self.storage.__setitem__),
        )
        spec = importlib.util.spec_from_file_location("installer_mount", MODULE)
        self.module = importlib.util.module_from_spec(spec)
        with patch.dict(sys.modules, libcalamares=api):
            spec.loader.exec_module(self.module)
        self.module.subprocess = Mock()
        self.addCleanup(patch.stopall)
        patch.object(self.module.tempfile, "mkdtemp", return_value=self.target).start()

    def mount_calls(self):
        return [call for call in self.module.subprocess.run.call_args_list
                if call.args[0][0] == "mount"]

    def test_btrfs_uses_longer_bounded_deadline_for_root_and_subvolumes(self):
        self.assertIsNone(self.module.run())
        self.stock_mount.assert_not_called()
        calls = self.mount_calls()
        self.assertEqual(len(calls), 3)
        self.assertEqual([call.args[0][4] for call in calls],
                         ["defaults", "subvol=/@,defaults", "subvol=/@home,defaults"])
        for call in calls:
            self.assertEqual(call.args[0][1:3], ["-t", "btrfs"])
            self.assertTrue(call.kwargs["check"])
            self.assertGreater(call.kwargs["timeout"], 10)
        self.assertTrue(Path(self.target, "home").is_dir())
        self.assertEqual(self.storage["btrfsRootSubvolume"], "/@")

    def test_timed_out_mount_stops_before_creating_subvolumes(self):
        self.module.subprocess.SubprocessError = subprocess.SubprocessError
        self.module.subprocess.run.side_effect = subprocess.TimeoutExpired("mount", 60)
        result = self.module.run()
        self.assertIn("/dev/vda2", result[1])
        self.assertIn("timed out", result[1])
        self.module.subprocess.check_call.assert_not_called()
        self.assertNotIn("rootMountPoint", self.storage)

    def test_subvolume_mount_failure_stops_install(self):
        self.module.subprocess.SubprocessError = subprocess.SubprocessError
        self.module.subprocess.run.side_effect = [None, None, subprocess.CalledProcessError(32, "mount"), None]
        with patch.object(self.module.os.path, "ismount", return_value=True):
            result = self.module.run()
        self.assertIn("/home", result[1])
        self.module.subprocess.run.assert_called_with(
            ["umount", "--recursive", "--", self.target], check=True, timeout=60)
        self.assertNotIn("rootMountPoint", self.storage)

    def test_ext4_still_uses_stock_helper(self):
        self.partition["fs"] = "ext4"
        self.stock_mount.return_value = 0
        self.assertIsNone(self.module.run())
        self.stock_mount.assert_called_once_with("/dev/vda2", self.target + "/", "ext4", "defaults")
        self.assertFalse(self.mount_calls())


if __name__ == "__main__":
    unittest.main()
