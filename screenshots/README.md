# Pictures of Viareto

Every picture here shows the real program on a real system. Pull requests and the documentation use them, and a reviewer compares them with the ones from before.

## Take them

```sh
cargo xtask gui-capture
```

The command writes to `target/gui-capture`, with the folders and names of this one:

- **macOS.** The windows are photographed where the user does not see them, so it is safe on a Mac that somebody uses. The test exports PNG files in sRGB. If AppKit returns a solid outline for the glass picker, the test asks WindowServer for that window alone. If the picture is empty, the test waits for up to three more frames of the same appearance. After four unsuccessful attempts it names the missing picture. Retry in an active desktop session. The menu needs the screen, and is only there with `VIARETO_TEST_SCREEN` set.
- **Windows.** The windows are on the screen and take the keyboard, so it needs `VIARETO_TEST_SCREEN`, on a machine that nobody uses. They have the colors that the user chose for apps. Run it once with the light and once with the dark ones.
- **Linux.** The windows are drawn by GNOME on Fedora 45 and by KDE Plasma on Ubuntu 26.04, in new containers. It needs `docker` and what the build needs. The pictures show the whole desktop. On Plasma, `linux-kde-qt` marks the windows drawn by the Qt test program in Breeze, including the picker, the two editors, dialogs, waiting links, History, the log and the menu opened by a shortcut. The test also reads the panel menu over D-Bus. In `at-pointer` and `beside-pointer`, the pointer is at (570, 430) in a 1400 × 1000 desktop. The camera leaves out the cursor. The test checks the position and focus of the window itself. The `x11-pointer` and `x11-quiet` pictures show the same Qt picker with its pointer on an isolated Xvfb display with Openbox, running alongside the Plasma session. The `x11` and `x11-edge` menu pictures show the shortcut menu near opposite corners on that display. In `restored`, Settings has its normal size again after being maximized, closed and reopened. The Plasma build of the application test draws the translated windows and the long and right-to-left examples. `linux-kde` without `qt` still shows the GTK application.

On Windows the command also lets [Axe.Windows](https://github.com/microsoft/axe-windows) look at each window and dialog that it photographs. It fails when there is a finding, after the pictures are written. The program is brought from its releases, with a fixed version and SHA-256, to `target/axe-windows`.

In a pull request, the label `ci-screenshots` takes the pictures on every system. They are the artifacts `pictures-macOS`, `pictures-Windows` and `pictures-Linux` of the workflow Captures. Without the label a notice says when the interface has changed.

Beside the pictures is a list for each system, such as `linux-kde.json`: the version of the system and of the desktop, the scale, the commit, whether the tree had other changes, and the size and SHA-256 of each file. It is not committed. Copy what matters from it into the pull request.

The shell tests show the samples from `crates/ui-model/src/samples.rs`. For [translation](translation), `apps/viareto/tests/windows.rs` draws the application's settings and rule editor with the same in-memory settings on every platform. `general-en` follows the system language of the test. `general-ru` shows the same settings after choosing Russian. The [layout examples](../docs/translation.md#check-the-layout) show longer text in `general-long` and Arabic labels in `general-rtl`. The names are made up. Never commit a picture with somebody's links, rules or profiles.

The `macos-services` pictures in [translation](translation) show the Services menu that AppKit builds for selected text in a test editor. Viareto supplies the two link commands. The other services and their order depend on the machine. Only the disposable macOS runner registers the test application and switches the language and appearance for these pictures. It restores both on exit. The test checks the menu background and the contrast of its labels.

The [browser profile notices](profiles) use the application's Browsers page with synthetic browser entries. On the Mac, two editions of Firefox share one folder. The first notice names the two switches in Files & Folders. Safari has its own button. The last notice separates unsupported browsers from untested ones. The Windows and Linux examples exercise the same error states without Mac-specific controls.

| Desktop | English | Russian |
| --- | --- | --- |
| macOS | [Light](profiles/macos-profiles-en-light.png) · [Dark](profiles/macos-profiles-en-dark.png) | [Light](profiles/macos-profiles-ru-light.png) · [Dark](profiles/macos-profiles-ru-dark.png) |
| Windows | [Light](profiles/windows-profiles-en-light.png) · [Dark](profiles/windows-profiles-en-dark.png) | [Light](profiles/windows-profiles-ru-light.png) · [Dark](profiles/windows-profiles-ru-dark.png) |
| GNOME | [Light](profiles/linux-gnome-profiles-en-light.png) · [Dark](profiles/linux-gnome-profiles-en-dark.png) | [Light](profiles/linux-gnome-profiles-ru-light.png) · [Dark](profiles/linux-gnome-profiles-ru-dark.png) |
| Plasma with GTK | [Light](profiles/linux-kde-profiles-en-light.png) · [Dark](profiles/linux-kde-profiles-en-dark.png) | [Light](profiles/linux-kde-profiles-ru-light.png) · [Dark](profiles/linux-kde-profiles-ru-dark.png) |
| Plasma with Qt | [Light](profiles/linux-kde-qt-profiles-en-light.png) · [Dark](profiles/linux-kde-qt-profiles-en-dark.png) | [Light](profiles/linux-kde-qt-profiles-ru-light.png) · [Dark](profiles/linux-kde-qt-profiles-ru-dark.png) |

The [capture run](https://github.com/stokaro/viareto/actions/runs/52643786234) produced the 16 Windows and Linux examples above at 1×. The Mac [profile notices](profiles), [browser list](settings/macos-browsers-light.png), [end of the list](settings/macos-browsers-end-light.png) and [store examples](store/macos-browsers-en-light.png) use [this revision](https://github.com/stokaro/viareto/commit/a8ebf13d93a22550505cf4db68de92dbe32e0deb) on macOS 27.3 at 2×. The arrows beside each browser move that row. The [running browser](settings/macos-running-light.png) and the [row with launch arguments](settings/macos-arguments-list-dark.png) show the same columns after [the alignment fix](https://github.com/stokaro/viareto/commit/87aef51ae8d66263aa8ddb869b74ead50868b707) on macOS 27.3 at 2×. Synthetic browsers can have a generic icon if the test machine lacks that app.

In the [Slack examples](translation), `slack-apps` shows two test workspaces. In `slack-diagnostics`, Viareto cannot read the list. The pictures show both languages and both appearances on macOS, Windows, GNOME and the Qt shell on Plasma. The test uses no account.

[The installed Plasma application](plasma) was photographed separately with both shell packages installed. These pictures follow a [manual session](../docs/reference/platforms.md#using-the-installed-plasma-application) with two test browsers and include the menu that the panel itself displays. The fixture camera does not replace them.

The [sandbox pictures](sandbox) show the Mac rule editor with a shortcut saved by another edition. The application test uses the real AppKit controls and a system fixture that reports the sandbox restriction. These pictures cover both languages and both appearances.

Three more show the installed sandbox build with the real browsers on a new machine of GitHub Actions with macOS 26.7.3, taken by [the profile test](../xtask/src/check-browser-profiles.sh): [the question](sandbox/macos-profiles-ask-en-light.png) on the page Browsers, [the panel of the system](sandbox/macos-profiles-panel-en-light.png) and [the list afterward](sandbox/macos-profiles-allowed-en-light.png). Five are about the script for other browsers: [the offer](sandbox/macos-script-ask-en-light.png), [the panel](sandbox/macos-script-panel-en-light.png), [the page with the script](sandbox/macos-script-added-en-light.png), [the profiles of Firefox](sandbox/macos-script-profiles-en-light.png) and [a script that was changed](sandbox/macos-script-changed-en-light.png). All profiles were made for the test. There are no pictures in Russian or in the dark appearance.

The [store pictures](store) show the test desktop in free mode in English and Russian. On the Mac the fixture has the sandbox's browser capabilities. The Windows example shows two profiles of Chrome. The picker, the saved browser order and the Rules page come from the application with an in-memory system. The General page shows the offer, pending request, active trial, expiration and purchase on both platforms. Dates and the one-time price are test data. No store purchase or store identity is involved. On the Mac [the edition for the Mac App Store](../docs/development.md#package-for-the-mac-app-store) has these controls. Windows has them in the tests only. Linux has no restricted mode. The shared Advanced sample no longer shows a trial.

[The captures](https://github.com/stokaro/viareto/actions/runs/53009224992) for [#457](https://github.com/stokaro/viareto/issues/457) used one [source](https://github.com/stokaro/viareto/commit/94f86db) on macOS 26.7.3 arm64 at 1× and Windows Server 2025 x64 at 100%. In both languages and both appearances the terms and the buttons fit in General. While a request waits its button disappears. The picker is from before, because it did not change.

| General | Mac in English | Windows in English | Mac in Russian | Windows in Russian |
| --- | --- | --- | --- | --- |
| Offer | [Light](store/macos-offer-en-light.png) · [Dark](store/macos-offer-en-dark.png) | [Light](store/windows-offer-en-light.png) · [Dark](store/windows-offer-en-dark.png) | [Light](store/macos-offer-ru-light.png) · [Dark](store/macos-offer-ru-dark.png) | [Light](store/windows-offer-ru-light.png) · [Dark](store/windows-offer-ru-dark.png) |
| Waiting | [Light](store/macos-starting-en-light.png) · [Dark](store/macos-starting-en-dark.png) | [Light](store/windows-starting-en-light.png) · [Dark](store/windows-starting-en-dark.png) | [Light](store/macos-starting-ru-light.png) · [Dark](store/macos-starting-ru-dark.png) | [Light](store/windows-starting-ru-light.png) · [Dark](store/windows-starting-ru-dark.png) |
| Active | [Light](store/macos-trial-en-light.png) · [Dark](store/macos-trial-en-dark.png) | [Light](store/windows-trial-en-light.png) · [Dark](store/windows-trial-en-dark.png) | [Light](store/macos-trial-ru-light.png) · [Dark](store/macos-trial-ru-dark.png) | [Light](store/windows-trial-ru-light.png) · [Dark](store/windows-trial-ru-dark.png) |
| Ended | [Light](store/macos-ended-en-light.png) · [Dark](store/macos-ended-en-dark.png) | [Light](store/windows-ended-en-light.png) · [Dark](store/windows-ended-en-dark.png) | [Light](store/macos-ended-ru-light.png) · [Dark](store/macos-ended-ru-dark.png) | [Light](store/windows-ended-ru-light.png) · [Dark](store/windows-ended-ru-dark.png) |
| Bought | [Light](store/macos-owned-en-light.png) · [Dark](store/macos-owned-en-dark.png) | [Light](store/windows-owned-en-light.png) · [Dark](store/windows-owned-en-dark.png) | [Light](store/macos-owned-ru-light.png) · [Dark](store/macos-owned-ru-dark.png) | [Light](store/windows-owned-ru-light.png) · [Dark](store/windows-owned-ru-dark.png) |

In the direct Mac download, General offers a local trial, a link to buy the app and a button to paste a license key. The [capture job](https://github.com/stokaro/viareto/actions/runs/53147476955/job/164578908966) used the [download offer](https://github.com/stokaro/viareto/commit/142792b94ccc26c5e998d0bd10d06d6f8eb93444) on macOS 26.7.3 arm64 at 1×.

| General | Light | Dark |
| --- | --- | --- |
| English | [Light](store/macos-download-en-light.png) | [Dark](store/macos-download-en-dark.png) |
| Russian | [Light](store/macos-download-ru-light.png) | [Dark](store/macos-download-ru-dark.png) |

The [Windows share pictures](share) show the rule editor and log with the Windows share target available. They use WinUI, a test system and two example addresses, in English and Russian and both appearances. Only the Windows MSIX adds that channel. These pictures do not exercise a share from another application.

### Updates of the direct Mac download

The [update test](../release/paddle/check-updates.sh) took these in [CI](https://github.com/stokaro/viareto/actions/runs/53160156024) on macOS 15.8.3 at 1×, with an older number on the installed copy and a local server. Sparkle draws [the question before the daily check](updates/macos-15-question-light.png), [the window with what is new](updates/macos-15-offer-light.png) and the one for the installation. [General](updates/macos-15-general-light.png) shows a version that the daily check has found. In the [last picture](updates/macos-15-waits-light.png) the user has pressed "Install and Relaunch" while a link waits. Viareto ends after the answer.

### Opening the Mac picker

The pointer starts in the empty margin at a rounded corner. No browser is highlighted. Moving over the second entry highlights it. Moving out of the window clears the highlight and keeps the panel open. The [waiting links](picker/macos-list-light.png) example shows the same initial state with several links.

| Picker | Light | Dark |
| --- | --- | --- |
| Mac at rest | [Light](picker/macos-light.png) | [Dark](picker/macos-dark.png) |
| Mac with a long address | [Light](picker/macos-long-light.png) | [Dark](picker/macos-long-dark.png) |
| Mac over a profile | [Light](picker/macos-hover-light.png) | [Dark](picker/macos-hover-dark.png) |
| Mac after the pointer leaves | [Light](picker/macos-exit-light.png) | [Dark](picker/macos-exit-dark.png) |
| Windows | [Light](picker/windows-light.png) | [Dark](picker/windows-dark.png) |
| GNOME | [Light](picker/linux-gnome-light.png) | [Dark](picker/linux-gnome-dark.png) |
| Plasma with GTK | [Light](picker/linux-kde-light.png) | [Dark](picker/linux-kde-dark.png) |
| Plasma with Qt | [Light](picker/linux-kde-qt-row-light.png) | [Dark](picker/linux-kde-qt-row-dark.png) |

The Mac pictures use AppKit on macOS 27.3 at 2× with sample data. With six medium icons the [picker](picker/macos-light.png) now measures 472 × 168 points, down from [522 × 194](https://github.com/stokaro/viareto/blob/3684a4fc88e0c784a1fdab3ebb621baabf2d91cf/screenshots/picker/macos-light.png). The icons, names and link buttons keep their size. The [Windows and Linux captures](https://github.com/stokaro/viareto/actions/runs/52815745671) show the unchanged initial selection on those desktops at 1×.

### A link arrives while another app has the keyboard

The Mac picker starts with no highlight. Moving over a profile highlights just that entry. Moving to Copy clears the profile highlight and tints the Copy symbol. The address and the keyboard hint stay in place.

| Picker | Light | Dark |
| --- | --- | --- |
| Mac at rest | [Light](picker/macos-quiet-light.png) | [Dark](picker/macos-quiet-dark.png) |
| Mac over a profile | [Light](picker/macos-quiet-hover-light.png) | [Dark](picker/macos-quiet-hover-dark.png) |
| Mac over Copy | [Light](picker/macos-quiet-copy-light.png) | [Dark](picker/macos-quiet-copy-dark.png) |
| Windows | [Light](picker/windows-quiet-light.png) | [Dark](picker/windows-quiet-dark.png) |
| GNOME | [Light](picker/linux-gnome-quiet-light.png) | [Dark](picker/linux-gnome-quiet-dark.png) |
| Plasma with GTK | [Light](picker/linux-kde-quiet-light.png) | [Dark](picker/linux-kde-quiet-dark.png) |
| Plasma with Qt | [Light](picker/linux-kde-qt-quiet-light.png) | [Dark](picker/linux-kde-qt-quiet-dark.png) |

The Mac picker examples here and in the store folder use AppKit on macOS 27.3 at 2×. The [earlier capture run](https://github.com/stokaro/viareto/actions/runs/52731315588) shows the previous spacing and wider corners on macOS 26.7.3 at 1×. The other desktops show the initial state at 1×. The sample uses the icons available on each test system.

### Editing the address on Mac

Use the [checkmark](picker/macos-edit-light.png) to keep an edit in the picker. Copy leaves the picker open. The link opens when you choose a browser. The cross discards the current edit. For an [invalid address](picker/macos-no-link-dark.png), only the cross is available next to the field.

On macOS 26 and later, AppKit draws the glass behind the picker. Its corners follow the shape of the [Settings window](settings/macos-browsers-light.png). To see the blur, compare the [light](picker/macos-glass-light.png) and [dark](picker/macos-glass-dark.png) examples. A separate local test captured two windows together on macOS 27.3 at 2×. The front window is the real picker with example profiles. The other window contains sample text. No part of the user's desktop is in the image.

## Names

`TOPIC/SYSTEM[-PART][-LOOK].png`

| Part | Values |
| --- | --- |
| `TOPIC` | The surface: `settings`, `rules`, `script-editor`, `history`, `log`, `welcome`, `picker`, `menu`. The messages over other windows are in `dialogs`. A topic can also be a feature, such as `packages`. |
| `SYSTEM` | `macos`, `windows`, `linux-gnome`, `linux-kde` or `linux-kde-qt`. A version follows where it matters, such as `macos-15`. |
| `PART` | The page or the state, such as `browsers` or `editor`. |
| `LOOK` | `light` or `dark` |

A new picture replaces the one with the same name. `prototype` has the drawings from before the program and does not change.

## Commit and review

Commit the pictures that a change makes different, and no others: the clock of a desktop is in every new one. In the description of a pull request, link to them with the hash of the commit, because a branch goes away.

The reviewer looks at each system for itself:

- The controls, the font and the distances are those of the system, in light and in dark.
- No text is cut, and nothing lies over something else.
- The same page has the same content on each system, unless the ledger says that a feature is missing there.

## What is missing

The command takes no pictures of the menu that the panel of a Linux desktop opens, of the questions that a system asks, and of windows on a second screen or with another scale. Such a picture is taken by hand, and the pull request says how. What nobody could photograph is unverified, and the pull request says that too.
