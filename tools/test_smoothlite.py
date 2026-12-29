"""Offline release checks. No test may contact GitHub or start the application."""
from contextlib import ExitStack
import json
import os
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
        self.live = {"assets": self.assets, "tag_name": sl.TAG, "prerelease": False,
                     "html_url": "test", "id": 2, "draft": False, "target_commitish": self.head}
        self.draft = dict(self.live, draft=True)
        self.tag = {"sha": self.head}
        self.api.side_effect = [{"tag_name": "v0.0.1"}, [], {"sha": self.head},
                                self.draft, self.live, self.tag]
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

    def test_untagged_draft_on_second_page_blocks_push(self):
        self.api.side_effect = [{"tag_name": "v0.0.1"}, [{"tag_name": "older"}] * 100, [self.draft]]
        with self.assertRaisesRegex(RuntimeError, "draft already"):
            sl.publish(self.notes, sl.TAG)
        self.api.assert_called_with("releases?per_page=100&page=2")
        self.assertFalse(any("push" in c.args for c in self.remote.call_args_list))
        self.run.assert_not_called()

    def test_tag_created_during_upload_blocks_publication(self):
        self.remote.side_effect = ["", "", "unexpected-tag"]
        with self.assertRaisesRegex(RuntimeError, "during upload"):
            sl.publish(self.notes, sl.TAG)
        self.assertFalse(any("edit" in c.args for c in self.run.call_args_list))

    def test_modified_draft_stays_unpublished(self):
        self.draft["target_commitish"] = "different"
        with self.assertRaisesRegex(RuntimeError, "draft metadata"):
            sl.publish(self.notes, sl.TAG)
        self.assertFalse(any("edit" in c.args for c in self.run.call_args_list))

    def test_wrong_live_commit_is_reported(self):
        self.tag["sha"] = "different"
        with self.assertRaisesRegex(RuntimeError, "different commit"):
            sl.publish(self.notes, sl.TAG)

    def test_wrong_digest_stays_draft(self):
        self.assets[0]["digest"] = "sha256:wrong"
        with self.assertRaisesRegex(RuntimeError, "checksums"):
            sl.publish(self.notes, sl.TAG)
        self.assertFalse(any("edit" in call.args for call in self.run.call_args_list))

    def test_publish_checks_live_assets(self):
        sl.publish(self.notes, sl.TAG)
        self.assertIn("--draft=false", self.run.call_args_list[-1].args)
        self.assertEqual(self.api.call_args_list[-2].args, ("releases/latest",))
        self.api.assert_called_with(f"commits/{sl.TAG}")

    def test_cargo_cannot_use_installed_config(self):
        def fake_cargo(*args, env, **kwargs):
            home = Path(env["SMOOTH_HOME"])
            self.assertEqual(home.parent, self.root / "temp")
            self.assertTrue(home.is_dir())
            self.assertEqual(os.environ["SMOOTH_HOME"], "existing")
            (home / "config.toml").write_text("test", "utf8")
        self.run.side_effect = fake_cargo
        with patch.object(sl, "CACHE", self.root), patch.dict(os.environ, SMOOTH_HOME="existing"):
            sl.test()
        self.assertFalse(Path(self.run.call_args.kwargs["env"]["SMOOTH_HOME"]).exists())

    def test_profile_in_wide_string_is_detected(self):
        with self.assertRaisesRegex(RuntimeError, "profile path"):
            sl.inspect_bytes("exe", str(Path.home()).encode("utf-16le"))
