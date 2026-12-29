"""Exercise two TUF clients on the Linux archives. Never run their contents."""

import subprocess
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import unquote

from archives import WrongPackage, inspect, pair

from securesystemslib.signer import CryptoSigner
from tuf.api import exceptions as errors
from tuf.api.metadata import (
    MetaFile, Metadata, Root, Snapshot, TargetFile, Targets, Timestamp
)
from tuf.ngclient import Updater
from tuf.ngclient.fetcher import FetcherInterface


# All roles have separate, temporary test keys. No key is saved.
KEYS = {
    role: CryptoSigner.generate_ed25519()
    for role in ("root", "targets", "snapshot", "timestamp")
}
NOW = datetime.now(timezone.utc)
VALID = NOW + timedelta(days=1)
SITE = "https://updates.invalid/"


class OfflineFeed(FetcherInterface):
    def __init__(self, folder):
        self.folder = folder
        self.requests = []

    def _fetch(self, url):
        assert url.startswith(SITE) and "?" not in url and "#" not in url
        name = unquote(url.removeprefix(SITE))
        self.requests.append(name)
        path = (self.folder / name).resolve()
        assert path.is_relative_to(self.folder.resolve())
        if not path.is_file():
            raise errors.DownloadHTTPError("not found", 404)
        yield path.read_bytes()


def signed(role, signer=None):
    item = Metadata(role)
    item.sign(signer or KEYS[role.type])
    return item.to_bytes()


def bootstrap():
    root = Root(expires=VALID)
    for name, key in KEYS.items():
        root.add_key(key.public_key, name)
    return signed(root)


def release(version, artifacts, expiry=VALID, other_signer=None):
    feed = {}
    files = {}
    for archive in artifacts.values():
        name, data = archive.name, archive.read_bytes()
        info = TargetFile.from_data(name, data, ["sha256"])
        files[name] = info
        feed[f"packages/{info.hashes['sha256']}.{name}"] = data
    targets = signed(Targets(version, expires=VALID, targets=files), other_signer)
    snapshot = signed(Snapshot(version, expires=VALID, meta={
        "targets.json": MetaFile.from_data(version, targets, ["sha256"])
    }))
    ref = MetaFile.from_data(version, snapshot, ["sha256"])
    timestamp = signed(Timestamp(version, expires=expiry, snapshot_meta=ref))
    feed["meta/timestamp.json"] = timestamp
    feed[f"meta/{version}.snapshot.json"] = snapshot
    feed[f"meta/{version}.targets.json"] = targets
    return feed


class Trial:
    def __init__(self, folder, root):
        self.dir = folder
        for sub in ("meta", "packages", "cache", "staging", "python"):
            (folder / sub).mkdir()
        (folder / "trusted-root.json").write_bytes(root)
        self.root = root

    def publish(self, records):
        for name, data in records.items():
            (self.dir / name).write_bytes(data)

    def python(self):
        self.feed = OfflineFeed(self.dir)
        client = Updater(
            str(self.dir / "python"), SITE + "meta/",
            target_base_url=SITE + "packages/", fetcher=self.feed,
            bootstrap=self.root,
        )
        client.refresh()
        return client

    def rust(self, name=None, errors=()):
        exe = Path(__file__).parent / "target/debug/viareto-research-updates"
        args = [exe.resolve()] + ([name] if name else [])
        run = subprocess.run(args, cwd=self.dir, capture_output=True, text=True, timeout=60)
        if errors:
            assert run.returncode == 1 and any(e in run.stderr for e in errors), run.stderr
        else:
            assert run.returncode == 0, run.stderr

    def verify(self, files, output):
        client = self.python()
        self.rust()
        print("Metadata requests", *self.feed.requests)
        for (cpu, shell), archive in files.items():
            name = archive.name
            data = archive.read_bytes()
            target = client.get_targetinfo(name)
            to = self.dir / "python" / name
            client.download_target(target, str(to))
            self.rust(name)
            saved = self.dir / "staging" / name
            assert data == to.read_bytes() == saved.read_bytes()
            inspect(saved, cpu, shell)
            other_shell = "gtk" if shell == "plasma" else "plasma"
            other_cpu = "aarch64" if cpu == "x86_64" else "x86_64"
            refused(WrongPackage, lambda: inspect(saved, cpu, other_shell))
            refused(WrongPackage, lambda: inspect(saved, other_cpu, shell))

            source = self.dir / "packages" / f"{target.hashes['sha256']}.{name}"
            other = files[cpu, other_shell].read_bytes()
            damaged = data[:-1] + bytes([data[-1] ^ 1])
            for bad in (damaged, data[:-1], other):
                source.write_bytes(bad)
                refused(
                    (errors.LengthOrHashMismatchError, errors.DownloadLengthMismatchError),
                    lambda: client.download_target(target, str(to)),
                )
                self.rust(name, ("HashMismatch", "MaxSizeExceeded"))
                assert data == to.read_bytes() == saved.read_bytes()
            source.write_bytes(data)
            if output:
                folder = output / cpu
                folder.mkdir(parents=True, exist_ok=True)
                (folder / f"{shell}.tar.gz").write_bytes(saved.read_bytes())
            print(cpu, shell, "accepted, then refused 2 wrong editions and 3 bad downloads")


def refused(error, action):
    try:
        action()
    except error:
        return
    raise AssertionError(f"expected {error}")


def check(before, after, output):
    root = bootstrap()
    with TemporaryDirectory() as test:
        trial = Trial(Path(test), root)
        old = release(1, before)
        trial.publish(old)
        trial.verify(before, output / "before" if output else None)
        trial.publish(release(2, after))
        trial.verify(after, output / "after" if output else None)
        trial.python()
        trial.rust()
        print("Unchanged repository", *trial.feed.requests)
        assert not any(name.startswith("packages/") for name in trial.feed.requests)
        trial.publish({"meta/timestamp.json": old["meta/timestamp.json"]})
        refused(errors.BadVersionNumberError, trial.python)
        trial.rust(errors=("OlderMetadata",))

    # Do not let one negative test change the other's local metadata.
    expired = NOW - timedelta(days=1)
    for options, error, rust_error in (
        ({"expiry": expired}, errors.ExpiredMetadataError, "ExpiredMetadata"),
        ({"other_signer": CryptoSigner.generate_ed25519()},
         errors.UnsignedMetadataError, "SignatureThreshold"),
    ):
        with TemporaryDirectory() as fresh:
            trial = Trial(Path(fresh), root)
            trial.publish(release(1, after, **options))
            refused(error, trial.python)
            trial.rust(errors=(rust_error,))
    print("Both clients rejected a replay, expired metadata and an untrusted targets key.")


def main(before, after, output=None):
    if output is None:
        check(before, after, None)
        return
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    # Keep both versions private until even the last negative test has
    # finished. A failed trial must leave no input for the exchange script.
    with TemporaryDirectory(dir=output.parent) as work:
        staging = Path(work) / "verified"
        staging.mkdir(mode=0o700)
        check(before, after, staging)
        # Claim only a fresh name, even if another trial finished during
        # validation. Publish both builds in one rename on the same volume.
        output.mkdir(mode=0o700)
        try:
            staging.rename(output)
        except OSError:
            output.rmdir()
            raise


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) not in (3, 4):
        raise SystemExit("Run python3 trial.py BEFORE AFTER [OUTPUT] without -O.")
    earlier, later = pair(sys.argv[1], sys.argv[2])
    main(earlier, later, Path(sys.argv[3]) if len(sys.argv) == 4 else None)
