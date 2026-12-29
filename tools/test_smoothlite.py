"""Offline release checks. No test may contact GitHub or start the application."""
from contextlib import ExitStack
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import smoothlite as sl


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.root = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        stack.enter_context(patch.object(sl, "ROOT", self.root))
        self.head = "c" * 40
        self.out = self.root / "out" / f"{sl.TAG}-{self.head[:12]}"
        self.out.mkdir(parents=True)
        self.notes = self.out / "notes.md"
        self.notes.write_text("Test release", "utf8")
        sums = {}
        for name in (sl.EXE, sl.ARCHIVE):
            (self.out / name).write_bytes(name.encode())
            sums[name] = sl.sha(name.encode())
        (self.out / "build.json").write_text(json.dumps({"commit": self.head, "sha256": sums}), "utf8")
        self.assets = [{"name": n, "size": len(n), "state": "uploaded", "digest": "sha256:" + d}
                       for n, d in sums.items()]
        self.git = stack.enter_context(patch.object(sl, "git", return_value="main"))
        self.remote = stack.enter_context(patch.object(sl, "remote_git", return_value=""))
        self.run = stack.enter_context(patch.object(sl, "run"))
        self.run.return_value = json.dumps({"isDraft": True, "targetCommitish": self.head, "databaseId": 2})
        self.api = stack.enter_context(patch.object(sl, "api"))
        self.live = {"assets": self.assets, "tag_name": sl.TAG, "prerelease": False, "html_url": "test"}
        self.api.side_effect = [{"tag_name": "v0.0.1"}, {"sha": self.head}, {"assets": self.assets}, self.live]
        stack.enter_context(patch.object(sl, "clean_head", return_value=self.head))
        self.check = stack.enter_context(patch.object(sl, "online_check", return_value="a" * 40))

    def test_requires_exact_confirmation(self):
        with self.assertRaises(RuntimeError):
            sl.publish(self.notes, None)
        self.check.assert_not_called()

    def test_modified_binary_cannot_ship(self):
        (self.out / sl.EXE).write_bytes(b"edited")
        with self.assertRaises(RuntimeError):
            sl.publish(self.notes, sl.TAG)
        self.check.assert_not_called()

    def test_existing_version_is_rejected(self):
        self.api.side_effect = [self.live]
        with self.assertRaisesRegex(RuntimeError, "already released"):
            sl.publish(self.notes, sl.TAG)
        self.remote.assert_not_called()

    def test_existing_tag_is_rejected(self):
        self.remote.return_value = "existing-tag"
        with self.assertRaisesRegex(RuntimeError, "Tag already"):
            sl.publish(self.notes, sl.TAG)
        self.run.assert_not_called()

    def test_wrong_digest_stays_draft(self):
        self.assets[0]["digest"] = "sha256:wrong"
        with self.assertRaisesRegex(RuntimeError, "checksums"):
            sl.publish(self.notes, sl.TAG)
        self.assertFalse(any("edit" in call.args for call in self.run.call_args_list))

    def test_publish_checks_live_assets(self):
        sl.publish(self.notes, sl.TAG)
        self.assertIn("--draft=false", self.run.call_args_list[-1].args)
        self.api.assert_called_with("releases/latest")

    def test_profile_in_wide_string_is_detected(self):
        with self.assertRaisesRegex(RuntimeError, "profile path"):
            sl.inspect_bytes("exe", str(Path.home()).encode("utf-16le"))
