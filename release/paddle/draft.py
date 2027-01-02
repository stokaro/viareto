"""Check a live release before signing and again before creating a GitHub draft."""

import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

REPOSITORY = "stokaro/viareto"
LICENSE_FINGERPRINT = "70e05e3e8ec221fb270757be93d84c96ad428e3b6b421232bc92dd57079eedb7"
EXAMPLE_UPDATE_KEY = "pfIShU4dEXqPd5ObYNfDBiQWcXozk7estwzTnF9BamQ="
FOLDER = Path("target/package/paddle-macos")


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def check_settings():
    env = os.environ
    if env["GITHUB_REPOSITORY"] != REPOSITORY or env["GITHUB_REF"] != "refs/heads/main":
        raise SystemExit("Dispatch this workflow on stokaro/viareto main.")
    if env["PADDLE_ENV"] != "live" or env["VIARETO_CHECKOUT_URL"] != "https://viareto.com/buy":
        raise SystemExit("Use the live Viareto checkout.")
    public = env["VIARETO_LIVE_LICENSE_PUBLIC_KEY"]
    if (not re.fullmatch("[0-9a-f]{64}", public)
            or hashlib.sha256(bytes.fromhex(public)).hexdigest() != LICENSE_FINGERPRINT):
        raise SystemExit("Wrong live license verification key.")
    key = env.get("VIARETO_UPDATE_PUBLIC_KEY", "")
    raw = base64.b64decode(key) if re.fullmatch("[A-Za-z0-9+/]{43}=", key) else b""
    if key == EXAMPLE_UPDATE_KEY or not any(raw) or base64.b64encode(raw).decode() != key:
        raise SystemExit("Set VIARETO_UPDATE_PUBLIC_KEY from Sparkle on the owner's Mac.")


def check_version(version):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit("Enter a stable version such as 1.0.0 without a v prefix.")
    info = json.loads(output("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    if [p["version"] for p in info["packages"] if p["name"] == "viareto"] != [version]:
        raise SystemExit("The requested version must match the Viareto package.")
    notes = Path("release/notes") / version
    for language in ("en", "ru"):
        page = notes / f"{language}.md"
        title, _, body = page.read_text(encoding="utf-8").partition("\n")
        if title != f"# Viareto {version}" or not body.strip():
            raise SystemExit(f"Check the title and contents of {page}.")
    return notes


def check_target(tag, sha):
    repo = f"repos/{REPOSITORY}"
    head = output("git", "rev-parse", "HEAD")
    main = output("gh", "api", f"{repo}/git/ref/heads/main", "--jq", ".object.sha")
    if head != sha or main != sha:
        raise SystemExit("The checkout and main must both match the dispatched commit.")
    tags = output("gh", "api", f"{repo}/git/matching-refs/tags/{tag}", "--jq", ".[].ref")
    releases = output("gh", "api", "--paginate", f"{repo}/releases?per_page=100", "--jq", ".[].tag_name")
    if f"refs/tags/{tag}" in tags.splitlines() or tag in releases.splitlines():
        raise SystemExit(f"Inspect the existing tag, draft or release for {tag}. Nothing was replaced.")


def run(action):
    check_settings()
    version = os.environ["VERSION"]
    notes = check_version(version)
    sha = os.environ["GITHUB_SHA"]
    tag = f"v{version}"
    check_target(tag, sha)
    if action != "draft":
        if FOLDER.exists() or FOLDER.is_symlink():
            raise SystemExit(f"Expected a fresh checkout without {FOLDER}.")
        return

    image = FOLDER / f"Viareto-{version}-paddle.dmg"
    checksum = image.with_suffix(".dmg.sha256")
    if (FOLDER.is_symlink() or set(FOLDER.iterdir()) != {image, checksum}
            or any(p.is_symlink() or not p.is_file() or not p.stat().st_size for p in (image, checksum))):
        raise SystemExit("Expected just the live Paddle image and its checksum.")
    digest = hashlib.sha256()
    with image.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    if checksum.read_bytes() != f"{digest.hexdigest()}  {image.name}\n".encode():
        raise SystemExit(f"Checksum mismatch for {image.name}.")
    subprocess.run(["xcrun", "stapler", "validate", image], check=True)
    subprocess.run(["gh", "release", "create", tag, "--repo", REPOSITORY,
                    "--draft", "--target", sha, "--title", f"Viareto {version}",
                    "--notes-file", notes / "en.md", image, checksum], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["check", "draft"])
    run(parser.parse_args().action)
