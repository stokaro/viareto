"""Dry checks for the manual release. No network, credentials or Mac needed."""

import base64
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import call, patch

import draft


class Release(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(directory.name)
        self.sha = "a" * 40
        env = patch.dict(os.environ, {
            "GITHUB_REPOSITORY": "stokaro/viareto",
            "GITHUB_REF": "refs/heads/main",
            "GITHUB_SHA": self.sha,
            "VERSION": "1.2.3",
            "PADDLE_ENV": "live",
            "VIARETO_CHECKOUT_URL": "https://viareto.com/buy",
            "VIARETO_LIVE_LICENSE_PUBLIC_KEY": "0c0ab0e1d7a3ce645ec56ca5f241d0469ba7a493a5bffb35cfa7fc9b79ab2239",
            "VIARETO_UPDATE_PUBLIC_KEY": base64.b64encode(bytes(range(32))).decode(),
        }, clear=True)
        env.start()
        self.addCleanup(env.stop)
        self.notes = Path("release/notes/1.2.3")
        self.notes.mkdir(parents=True)
        for language in ("en", "ru"):
            (self.notes / f"{language}.md").write_text("# Viareto 1.2.3\n\nChanges\n")
        self.folder = Path("target/package/paddle-macos")
        self.image = self.folder / "Viareto-1.2.3-paddle.dmg"
        self.checksum = self.folder / "Viareto-1.2.3-paddle.dmg.sha256"
        self.read = patch("draft.output").start()
        self.execute = patch("draft.subprocess.run").start()
        self.addCleanup(patch.stopall)
        self.workspace = '{"packages":[{"name":"viareto","version":"1.2.3"}]}'
        self.responses()

    def responses(self, head=None, main=None, tags="", releases=""):
        self.read.side_effect = [self.workspace, head or self.sha, main or self.sha, tags, releases]

    def package(self):
        self.folder.mkdir(parents=True)
        self.image.write_bytes(b"image")
        self.checksum.write_text(f"{hashlib.sha256(b'image').hexdigest()}  {self.image.name}\n")

    def test_check_does_not_create_a_release(self):
        draft.run("check")
        self.execute.assert_not_called()
        self.package()
        self.responses()
        with self.assertRaises(SystemExit):
            draft.run("check")

    def test_rejects_untrusted_inputs(self):
        for key, value in [
            ("GITHUB_REPOSITORY", "other/viareto"),
            ("GITHUB_REF", "refs/tags/main"),
            ("VERSION", "1.2.3-beta"),
            ("VERSION", "../1.2.3"),
            ("VERSION", "1.2.4"),
            ("PADDLE_ENV", "sandbox"),
            ("VIARETO_CHECKOUT_URL", "https://example.com/buy"),
            ("VIARETO_LIVE_LICENSE_PUBLIC_KEY", "ab" * 32),
            ("VIARETO_UPDATE_PUBLIC_KEY", ""),
            ("VIARETO_UPDATE_PUBLIC_KEY", "pfIShU4dEXqPd5ObYNfDBiQWcXozk7estwzTnF9BamQ="),
        ]:
            self.responses()
            with self.subTest(key=key), patch.dict(os.environ, {key: value}), self.assertRaises(SystemExit):
                draft.run("check")
        self.execute.assert_not_called()

    def test_recheck_before_upload(self):
        self.package()
        for state in [{"head": "b" * 40}, {"main": "c" * 40},
                      {"tags": "refs/tags/v1.2.3"}, {"releases": "v1.2.3\nv1.2.2"}]:
            self.responses(**state)
            with self.subTest(state=state), self.assertRaises(SystemExit):
                draft.run("draft")
        self.execute.assert_not_called()

    def test_rejects_a_different_image_or_an_extra_file(self):
        self.package()
        extra = self.folder / "Viareto-1.2.3-paddle-sandbox-unsigned.dmg"
        extra.touch()
        with self.assertRaises(SystemExit):
            draft.run("draft")
        extra.unlink()
        self.image.write_bytes(b"changed")
        self.responses()
        with self.assertRaises(SystemExit):
            draft.run("draft")
        self.execute.assert_not_called()

    def test_missing_release_notes_stop_signing(self):
        (self.notes / "ru.md").write_text("# Viareto 1.2.3\n")
        with self.assertRaises(SystemExit):
            draft.run("check")
        self.execute.assert_not_called()

    def test_api_error_does_not_count_as_an_available_tag(self):
        self.package()
        self.read.side_effect = [self.workspace, self.sha, self.sha, subprocess.CalledProcessError(1, "gh")]
        with self.assertRaises(subprocess.CalledProcessError):
            draft.run("draft")
        self.execute.assert_not_called()

    def test_rejects_an_image_symlink_even_when_the_checksum_matches(self):
        self.package()
        other = self.image.rename("other.dmg")
        self.image.symlink_to(other.absolute())
        with self.assertRaises(SystemExit):
            draft.run("draft")
        self.execute.assert_not_called()

    def test_failed_notarization_check_stops_upload(self):
        self.package()
        self.execute.side_effect = subprocess.CalledProcessError(1, "xcrun")
        with self.assertRaises(subprocess.CalledProcessError):
            draft.run("draft")
        self.assertEqual(self.execute.call_count, 1)
        self.assertEqual(self.execute.call_args.args[0][:3], ["xcrun", "stapler", "validate"])

    def test_only_the_two_live_files_go_to_a_draft_at_the_checked_commit(self):
        self.package()
        self.responses(tags="refs/tags/v1.2.30", releases="v1.2.2")
        draft.run("draft")
        self.assertEqual(self.execute.call_args_list, [
            call(["xcrun", "stapler", "validate", self.image], check=True),
            call(["gh", "release", "create", "v1.2.3", "--repo", "stokaro/viareto",
                  "--draft", "--target", self.sha, "--title", "Viareto 1.2.3",
                  "--notes-file", self.notes / "en.md", self.image, self.checksum], check=True),
        ])


if __name__ == "__main__":
    unittest.main()
