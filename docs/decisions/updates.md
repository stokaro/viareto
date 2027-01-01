# How to deliver updates

The [editions decision](editions.md) gives the Mac App Store and Microsoft Store control of their installations. Linux packages use their distribution's package manager. The [direct download for the Mac](../../release/paddle/README.md) updates itself with [Sparkle](#the-direct-download-for-the-mac). No other edition includes an update client. The development DMG and the manually signed verification image have no public feed.

On December 29, 2026, the owner deferred the decision on a built-in updater until the public direct downloads are chosen in [#3](https://github.com/stokaro/viareto/issues/3). On January 1, 2027, the owner asked for one in the direct download for the Mac. No direct channel or feed has been selected for Windows and Linux. The [Windows installer and ZIP](windows-packages.md) are candidates only if the owner chooses a direct channel. The [Linux archives](linux-packages.md#portable-archives) pose a problem we can already test. They have two processors and two toolkits, under the same product name and version.

## The direct download for the Mac

| Candidate | For | Against |
| --- | --- | --- |
| [Sparkle 2.11.2](https://sparkle-project.org) (MIT) | It checks an EdDSA signature of the feed, the notes and the image, replaces the application in one step, starts it again and has windows in the languages of macOS | A framework of 3 MB with programs of its own. Security fixes in it need a new version of Viareto |
| TUF with tough, as below | The same metadata for every system | Viareto would have to show the notes, replace a signed bundle and start it again. Sparkle does that already |
| A notice with a link to the website | No code that installs | Every user has to replace the application by hand, which the release guide asked for until now |

Viareto uses Sparkle. `cargo xtask paddle-package` takes its release with a fixed checksum and puts the framework without the XPC services into the application. Those are for an application in the App Sandbox.

```mermaid
flowchart LR
    N[release/notes] --> F[xtask update-feed]
    I[Notarized image] --> F
    K[Key in the keychain] --> F
    F --> W[viareto.com: signed feed and notes]
    I --> G[GitHub Releases: image]
    W --> S[Sparkle in Viareto]
    G --> S
    S --> U[The user sees what is new and confirms]
```

- **The feed** is `https://viareto.com/updates/mac.xml`. The address is in every copy, so it is on a domain of the owner. It has one item, the newest version. From every older one the way leads straight to it.
- **The image** is a file of the GitHub release `v<version>`. The feed has its length and its signature, so whoever can change the release cannot offer another file.
- **What is new** is in `release/notes/<version>`, in English and Russian. The window of the updater and the page with all changes on the website are made from these two files.
- **The signing key** is in the keychain of the owner and never in CI or on a server. The feed needs a signature too (`SURequireSignedFeed`), so whoever can change the website cannot offer an old version or other notes. An image has to pass the check before it is opened (`SUVerifyUpdateBeforeExtraction`).
- **The user decides.** Sparkle asks on a later start whether it may look once a day. General has a switch and "Check Now…". Nothing is installed without a confirmation (`SUAllowsAutomaticUpdates` is off).
- **Links come first.** Sparkle starts a minute after Viareto, or when the user asks for it. What it finds by itself is in the menu, in General and in a notice. Its window waits until the user wants it. While the picker or the window for waiting links is open, Viareto does not end for an update.
- **No profile.** Viareto does not turn on the system profile of Sparkle. A request has the versions of Viareto and Sparkle in its `User-Agent` and the language preference of macOS, as any request of a Mac app.

The verifiers of the store package, the sandbox build and the development image fail when they find Sparkle, one of its settings or the adapter.

A click between the end of the old version and the start of the new one starts Viareto as any click does. macOS can then start the old program once more. It opens the link, and the new version runs after the next start.

## Candidates for portable archives

| Candidate | What the user can rely on | What the application would have to do |
| --- | --- | --- |
| Manual replacement | A user can keep the old directory and install a complete new one offline. A checksum beside the archive detects a damaged copy. | Explain the choice of archive and provide an independent way to authenticate it. A checksum from the same source cannot do that. There is no automatic check. |
| A signed manifest and [Minisign](https://jedisct1.github.io/minisign/), with [minisign-verify 0.3.2](https://docs.rs/crate/minisign-verify/0.3.2) (MIT) | One detached signature can cover the version, release notes, download lengths and digests for every build. | Carry the verification key and define key rotation, freshness, monotonic versions, rollback protection and recovery. Signing an archive alone gives no policy for older signed files. |
| [The Update Framework](https://theupdateframework.io/docs/security/) (TUF) with [tough 0.24.1](https://docs.rs/crate/tough/0.24.1) (MIT or Apache-2.0) | The client starts from a trusted root. Signed metadata binds the target name, length and digest. Separate roles support expiration, rotation and rollback checks. | Keep the most recent metadata on disk across starts, operate the signing roles, renew metadata on time and handle unavailable servers and incorrect clocks. Pin the intended product, processor and shell locally. |

If there is a built-in updater, prefer TUF. Its extra metadata and operational cost buy explicit rules for key changes and replay. [Python TUF 7.0.1](https://pypi.org/project/tuf/7.0.1/) (MIT or Apache-2.0) serves as an independent reference. The [experiment](../../research/portable-updates/README.md) keeps both readers and all test signing code outside the product.

## Trial on December 29, 2026

The inputs were the artifacts of [CI for #356](https://github.com/stokaro/viareto/actions/runs/52409972814) and [CI for #379](https://github.com/stokaro/viareto/actions/runs/52477503255). Each had one GTK archive and one Plasma archive for each of x86_64 and AArch64. Both builds reported version `0.1.0-dev`. Build records identified the change from `aae445f` to `cc06282`. The test repository advanced from metadata version 1 to version 2. A public release would need a defined version order of its own.

An earlier pair from #356 and [#361](https://github.com/stokaro/viareto/actions/runs/52414589132) had different commit IDs but identical GTK programs on both processors. The trial now rejects an input pair if any edition has no changed executable. In the new pair the launcher, CLI and desktop binary all changed for each edition. The exchange checks the hashes of all three programs in **both** directories after each attempt, including the refused ones. In separate test copies we substituted only the other CLI after the switch or the rollback, in either directory. The hash check caught all sixteen cases across both processors and desktops before another CLI command ran.

Both clients accepted all eight files on macOS 27.3 arm64 and on Debian 13 for both architectures, with Rust 1.100.1 and Python 3.15.2 on the Mac and 3.13.5 on Linux. Both Linux runs used disposable containers with networking disabled. For **each** file both clients refused a changed byte, truncation and the other toolkit's archive in its place. The previous good copy stayed intact. The separate package check also refused a good archive when asked for the wrong shell or processor. Both clients rejected an older timestamp after a newer one, an expired timestamp and a targets signature from an unrelated key.

The [test harness](../../research/portable-updates) initially moved the two sets of verified archives separately. A failure during the last move left the first set on disk. A single directory rename now makes both sets available together. The same simulated failure leaves no files for the exchange step. A concurrent trial that finishes first keeps its own output.

On Debian 13 with [GNU coreutils 9.7](https://www.gnu.org/software/coreutils/manual/html_node/mv-invocation.html), the CLI registered the browser and wrote a setting in a temporary home. For all four combinations, an attempted exchange across filesystems failed and left the existing build working. Exchanging sibling directories switched the complete installation and exchanging them again restored it. The CLI ran after each step, reported Viareto as the default browser and kept the same settings, desktop registration and autostart fixture. The trial checked file contents.

A separate trial ran both pickers on x86_64 and AArch64 with Debian 13 under Xvfb and Openbox. A nonblocking lock attempt while each picker was open kept both installations intact. A second link reached the same window. Selecting a test browser delivered both links once each. After a normal exit, the exchange succeeded. Each desktop opened one more link on the other build and another after rollback, with no duplicates or changes to the four files checked. This [manual experiment](../../research/portable-updates/README.md#try-a-running-picker) depends on the current lock implementation. It does not settle concurrent launches, other users, graphical login, a crash during replacement or a live update service.

## Requirements for a direct channel on Windows and Linux

1. Build the client only for an explicitly supported download. Keep a store, package manager or developer build out of this path, even if a settings file moves between editions.
2. Keep the network off until there is an update policy and a user preference. The only background communication would be a check for updates. The reference client asked for the next root and timestamp on an unchanged repository. On a new version it also requested a snapshot and targets. These were local reads with an in-memory request log. A check can take several requests. A server would see an IP address and the requested paths. Use no installation ID, cookies, account, rules, links or history. Include release notes in verified metadata. Fetch the selected package only after confirmation.
3. Match a signed target to the local processor, shell and channel. Verify the entire download before extraction. Stage a complete installation beside the current one. Bound extraction, check the tree and its executables, and reject links and unexpected files. An installation with local changes, both shells or an unknown layout needs manual handling.
4. Defer replacement until the user can quit without interrupting the picker or losing queued links. Keep the launcher at its registered path. On Linux, [exchange the directories](https://man7.org/linux/man-pages/man2/rename.2.html) on a filesystem that supports it. Refuse an unsupported exchange and keep the working installation. Keep a known good copy through the next successful launch. Restoring those local files must not roll back the cache of trusted metadata.

[#46](https://github.com/stokaro/viareto/issues/46) remains open for implementation, distribution checks, CI against the selected feed, manual trials and the [privacy notice](../privacy.md). The trial uses disposable keys.
