"""Input and output guards for the local update trial. No binaries are run."""

import hashlib
import io
import json
import tarfile
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import trial
from archives import MACHINES, WrongPackage, inspect, pair


def package(base, cpu="x86_64", shell="gtk", *, commit="a" * 40, build="1",
            dirty=False, truncate=False, name="viareto", payload=None):
    """Supply the ELF machine header and optional synthetic program bytes."""
    target = cpu + "-unknown-linux-gnu"
    prefix = "viareto-" if shell == "gtk" else "viareto-plasma-"
    folder = f"{prefix}{build}-{target}"
    path = base / ("viareto-" + target) / (folder + ".tar.gz")
    path.parent.mkdir(parents=True, exist_ok=True)
    record = dict(name=name, target=target, dirty=dirty, commit=commit)
    header = b"\x7fELF\x02\x01" + bytes(12) + MACHINES[cpu].to_bytes(2, "little")
    if truncate:
        header = header[:-1]
    with tarfile.open(path, "w:gz") as archive:
        def add(filename, content, mode):
            entry = tarfile.TarInfo(f"{folder}/{filename}")
            entry.mode = mode
            entry.size = len(content)
            archive.addfile(entry, io.BytesIO(content))

        add("BUILD-INFO.json", json.dumps(record).encode(), 0o644)
        for program in ("viareto", "viareto-cli", "viareto-" + shell):
            body = b""
            if not truncate and program == "viareto-" + shell:
                body = build.encode() if payload is None else payload
            add(program, header + body, 0o755)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    Path(str(path) + ".sha256").write_text(f"{digest}  {path.name}\n")
    return path


class ArchiveTests(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)

    def test_bad_records_and_short_headers(self):
        for options in (dict(commit=""), dict(commit=" "), dict(commit="g" * 40),
                        dict(commit=None), dict(dirty=True), dict(dirty=None),
                        dict(name="another"), dict(truncate=True)):
            with self.subTest(**options), self.assertRaises(WrongPackage):
                inspect(package(self.folder, **options), "x86_64", "gtk")

    def test_wrong_edition(self):
        archive = package(self.folder)
        for cpu, shell in [("aarch64", "gtk"), ("x86_64", "plasma")]:
            with self.subTest(cpu=cpu, shell=shell), self.assertRaises(WrongPackage):
                inspect(archive, cpu, shell)

    def test_two_consistent_builds_on_different_commits(self):
        first, second = self.folder / "first", self.folder / "second"
        for cpu in MACHINES:
            for shell in ("gtk", "plasma"):
                package(first, cpu, shell)
                package(second, cpu, shell, build="2")
        with self.assertRaisesRegex(WrongPackage, "distinct builds"):
            pair(first, second)
        for cpu in MACHINES:
            package(second, cpu, "gtk", build="2", commit="b" * 40)
        with self.assertRaisesRegex(WrongPackage, "one commit"):
            pair(first, second)
        for cpu in MACHINES:
            last = package(second, cpu, "plasma", build="2", commit="b" * 40)
        before, after = pair(first, second)
        self.assertEqual(len(before), 4)
        self.assertEqual(before.keys(), after.keys())
        last.write_bytes(b"partial")
        with self.assertRaisesRegex(WrongPackage, "checksum"):
            pair(first, second)

    def test_every_edition_needs_a_program_change(self):
        first, second = self.folder / "first", self.folder / "second"
        for cpu in MACHINES:
            for shell in ("gtk", "plasma"):
                package(first, cpu, shell)
                package(second, cpu, shell, build="2", commit="b" * 40)
        # One archive still has the same programs under new metadata.
        package(second, "aarch64", "gtk", build="2", commit="b" * 40, payload=b"1")
        with self.assertRaisesRegex(WrongPackage, "unchanged programs in aarch64 gtk"):
            pair(first, second)

    def test_late_failure_leaves_no_exchange_input(self):
        def fail(_before, _after, staging):
            for part in ("before", "after"):
                (staging / part).mkdir()
            raise WrongPackage("failed the final check")

        with patch.object(trial, "check", fail), self.assertRaises(WrongPackage):
            trial.main({}, {}, self.folder / "output")
        self.assertEqual(list(self.folder.iterdir()), [])

    def test_move_failure_cannot_leave_one_version(self):
        def checked(_before, _after, staging):
            for part in ("before", "after"):
                (staging / part).mkdir()

        output = self.folder / "result"
        rename = Path.rename

        def fail(source, target):
            if target in (output, output / "after"):
                raise OSError("no space")
            return rename(source, target)

        with patch.object(trial, "check", checked), patch.object(Path, "rename", fail):
            with self.assertRaisesRegex(OSError, "no space"):
                trial.main({}, {}, output)
        self.assertEqual(list(self.folder.iterdir()), [])

    def test_another_trial_finishes_first(self):
        output = self.folder / "result"

        def competitor(_before, _after, _staging):
            output.mkdir()
            (output / "prior").write_text("keep")

        with patch.object(trial, "check", competitor), self.assertRaises(FileExistsError):
            trial.main({}, {}, output)
        self.assertEqual((output / "prior").read_text(), "keep")

    def test_never_reuse_an_old_output_directory(self):
        with patch.object(trial, "check") as run, self.assertRaises(FileExistsError):
            trial.main({}, {}, self.folder)
        run.assert_not_called()
