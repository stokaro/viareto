# Trying an update of the portable archives

This [experiment](https://github.com/stokaro/viareto/issues/364) compares two clients of [The Update Framework](https://theupdateframework.io/), or TUF. The [distribution decision](../../docs/decisions/updates.md) records the results. The experiment is outside the Rust workspace and ships in no package.

## Check the files

Use two **trusted** CI runs on different commits. Take the Linux artifacts from each, with one GTK and one Plasma archive per processor and their checksums. For example, while the artifacts of [#356](https://github.com/stokaro/viareto/pull/356) and [#379](https://github.com/stokaro/viareto/pull/379) are available, from this directory run

```sh
work=$(mktemp -d)
gh run download 52409972814 -R stokaro/viareto -p 'viareto-*-unknown-linux-gnu' -D "$work/earlier"
gh run download 52477503255 -R stokaro/viareto -p 'viareto-*-unknown-linux-gnu' -D "$work/later"
```

With the [pinned Rust toolchain](../../rust-toolchain.toml) and Python 3.13 or 3.15, build the small Rust reader and give the Python reference client its own environment.

```sh
cargo build --locked
python3 -m venv "$work/env"
"$work/env/bin/python" -m pip install --only-binary=:all: -r requirements.txt
"$work/env/bin/python" -B -m unittest test_trial
"$work/env/bin/python" trial.py "$work/earlier" "$work/later" "$work/verified"
```

The trial itself needs no network after setup. The inputs come from CI. A checksum beside a file detects an incomplete copy, and says nothing about who made it. The trial signs those inputs itself, with keys that exist only in that process. It cannot authenticate a public release.

- [archives.py](archives.py) reads the archives in place. It checks the three executables, ELF machine types, shell and clean build record. The four archives in each input must come from one commit. Use different commits and at least one changed executable in each of the four pairs. An earlier pair changed only metadata for GTK. Exercising an upgrade of that pair would miss a failure to replace the programs.
- [trial.py](trial.py) makes a local repository, signs each of the four roles with its own test key and gives each client a trusted root. The Python client records the names it requests. Its only transport reads local files. The [Rust reader](src/main.rs) has a separate cache, a filesystem transport and no HTTP feature.
- Each client must see the same bytes. Substitution, damage and truncation must all leave the previously verified file intact. Each client must reject a replay after seeing a newer timestamp. Check expiry and a targets signature from an unrelated key with fresh caches.
- The optional last argument names a new directory. The trial keeps the archives in a temporary directory until both clients have passed all checks. On macOS and Linux it reserves a fresh output directory and moves both versions into place with [one rename](https://docs.python.org/3/library/os.html#os.rename). It refuses to use an existing output directory, including one created during verification. Use the results only if the command succeeded.

## Try a switch and a rollback

[exchange.sh](exchange.sh) **executes the CLI** in each archive. Use only a disposable, unprivileged Linux container with a private home, no network and no mounts from the host. It must have GNU tar, gzip, GNU coreutils with `mv --exchange`, a second filesystem at `/dev/shm` and the [required glibc](../../docs/decisions/linux-packages.md#portable-archives).

Set `context` to an isolated Docker context, `image` to an existing Debian 13 image there, and `cpu` to its native `aarch64` or `x86_64`. Repeat on the other processor.

```sh
tar --format ustar -cf - exchange.sh -C "$work/verified" "before/$cpu" "after/$cpu" |
    docker --context "$context" run --pull=never --rm --network none --read-only \
        --tmpfs /tmp:rw,exec,nosuid,nodev,size=640m,mode=1777 --cap-drop=ALL \
        --user 65534:65534 -e VIARETO_DISPOSABLE=1 -i "$image" \
        sh -c 'cd /tmp && tar -xf - && sh exchange.sh'
```

The CLI sets a preference and registers itself for web links. The script supplies an autostart entry that points to the permanent location. It rejects a cross-filesystem exchange, installs the other build at that location and switches back. At each step it checks the build records and SHA-256 digests of the launcher, CLI and desktop program in both directories. It also checks the shell, `viareto-cli --version`, `default-browser --json` and the hashes of the files in the home directory. A missing autostart entry fails the check. This does not start a graphical login session, launch the picker or run an update from inside Viareto.

## Try a running picker

This optional trial needs a private X server and **no network or host mounts**. Use a disposable Debian 13 container with the [runtime libraries for both desktops](../../xtask/src/package/linux.rs), the Qt plugins for X11, the Breeze icons, Xvfb, xauth, openbox, xdotool, dbus-x11, fonts-dejavu-core, util-linux and coreutils 9.7. Set `desktop` to that local image. The test uses English at 1060 × 720, a fresh home per desktop and one fake browser. It clicks the browser in the picker on the virtual screen. The geometry is specific to these builds.

```sh
tar --format ustar -cf - exchange.sh picker.sh -C "$work/verified" "before/$cpu" "after/$cpu" |
    docker --context "$context" run --pull=never --rm --network none \
        --tmpfs /tmp:rw,exec,nosuid,nodev,size=640m,mode=1777 --cap-drop=ALL \
        --user 65534:65534 -e VIARETO_DISPOSABLE=1 -e VIARETO_PICKER=1 -i "$desktop" \
        sh -c 'cd /tmp && tar -xf - && sh exchange.sh'
```

With a link waiting for a choice, [picker.sh](picker.sh) attempts an exchange under an exclusive, nonblocking lock on the resident's `links.lock`. It expects a conflict, verifies both build records, sends another link and selects the browser for the pair. Only after both deliveries does the test request a normal shutdown with SIGTERM. It waits for the process to exit before trying the exchange again. A new link must reach the same browser once on the new build and once more with a different address after rollback.

This tests a single user, with no competing launch during the exchange. Rust's [current Unix implementation of File::try_lock](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) uses the same locking mechanism as [flock](https://man7.org/linux/man-pages/man1/flock.1.html). That can change. Also, the resident removes the lock file on exit. A production design has to coordinate launches and replacement directly. The absence of that file alone cannot prove that the path is idle.
