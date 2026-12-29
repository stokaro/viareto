"""Identify the portable Linux packages before the offline trial."""

import hashlib
import json
import tarfile
from pathlib import Path

MACHINES = {"aarch64": 183, "x86_64": 62}


class WrongPackage(Exception):
    pass


def inspect(path, machine, shell):
    """Read the three executables and the build record without installing them."""
    folder = path.name.removesuffix(".tar.gz")
    with tarfile.open(path, "r:gz") as archive:
        members = archive.getmembers()
        names = {m.name for m in members}
        if len(names) != len(members) or any(
            not (m.isfile() or m.isdir())
            or m.name.split("/")[0] != folder
            or set(m.name.split("/")).intersection(("", ".", ".."))
            for m in members
        ):
            raise WrongPackage("directory layout")
        programs = {m.name for m in members if m.isfile() and m.mode & 0o111}
        expected = ("viareto", "viareto-cli", "viareto-" + shell)
        if programs != {f"{folder}/{cmd}" for cmd in expected}:
            raise WrongPackage("program set")
        digests = {}
        for program in programs:
            content = archive.extractfile(program).read()
            header = content[:20]
            if (len(header) != 20 or header[:6] != b"\x7fELF\x02\x01"
                    or int.from_bytes(header[18:20], "little") != MACHINES[machine]):
                raise WrongPackage("processor")
            digests[Path(program).name] = hashlib.sha256(content).digest()
        record = json.load(archive.extractfile(f"{folder}/BUILD-INFO.json"))
        if (record["name"] != "viareto" or record["dirty"] is not False
                or record["target"] != machine + "-unknown-linux-gnu"):
            raise WrongPackage("build")
        commit = record["commit"]
        if (not isinstance(commit, str) or len(commit) not in (40, 64)
                or any(c not in "0123456789abcdef" for c in commit)):
            raise WrongPackage("expected a full commit ID")
        return commit, digests


def inputs(base):
    """Take a clean, matching pair for each architecture from a trusted CI run."""
    files = {}
    commits = set()
    programs = {}
    for machine in MACHINES:
        target = machine + "-unknown-linux-gnu"
        folder = Path(base, "viareto-" + target)
        for shell, prefix in (("gtk", "viareto-"), ("plasma", "viareto-plasma-")):
            path, = folder.glob(f"{prefix}[0-9]*-{target}.tar.gz")
            checksum = Path(str(path) + ".sha256").read_text().split()[0]
            if hashlib.sha256(path.read_bytes()).hexdigest() != checksum:
                raise WrongPackage(f"bad input checksum for {path.name}")
            commit, programs[machine, shell] = inspect(path, machine, shell)
            commits.add(commit)
            files[machine, shell] = path
    if len(commits) != 1:
        raise WrongPackage("the four archives must come from one commit")
    commit, = commits
    print("Input", commit)
    return commit, files, programs


def pair(earlier, later):
    """A second CI run for the same commit is not an upgrade in this trial."""
    old, before, previous = inputs(earlier)
    new, after, current = inputs(later)
    if old == new or any(before[k].name == after[k].name for k in before):
        raise WrongPackage("the trial needs two distinct builds on different commits")
    # A new timestamp and build record can conceal identical programs.
    # This experiment needs an executable change for every tested edition.
    for cpu, shell in previous:
        if previous[cpu, shell] == current[cpu, shell]:
            raise WrongPackage(f"unchanged programs in {cpu} {shell}")
    return before, after
