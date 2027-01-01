# Reference: platform mechanics and prior art

What each system offers a link router, and what other routers do. Checked on 17 December 2026 against the sources named in each line. A story that relies on a fact here verifies it on the real system first; correct this page when it is wrong.

## Preferred languages

Viareto reads the list at startup. The choice of interface language is separate from the regional formats for dates and times.

- macOS supplies an ordered list through [CFLocaleCopyPreferredLanguages](https://developer.apple.com/documentation/corefoundation/cflocalecopypreferredlanguages()). [CFBundleLocalizations](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundlelocalizations) declares the languages whose messages the app handles itself.
- On Windows, [GetUserPreferredUILanguages](https://learn.microsoft.com/en-us/windows/win32/api/winnls/nf-winnls-getuserpreferreduilanguages) with `MUI_LANGUAGE_NAME` returns the user's language tags, in order, as a list of zero-terminated strings.
- On Linux, [the message locale](https://www.gnu.org/software/gettext/manual/gettext.pdf#page=25) comes from the first nonempty value of `LC_ALL`, `LC_MESSAGES` and `LANG`. A [language list](https://docs.gtk.org/glib/func.get_language_names.html) in `LANGUAGE` can give several choices separated by colons. Viareto uses English for the C and POSIX locales and stops at C in a language list.

### Counts

Viareto calls the [Core Foundation decimal formatter](https://developer.apple.com/documentation/corefoundation/cfnumberformatter) on macOS. On Windows, [GetNumberFormatEx](https://learn.microsoft.com/en-us/windows/win32/api/winnls/nf-winnls-getnumberformatex) takes [a grouping size](https://learn.microsoft.com/en-us/windows/win32/api/winnls/ns-winnls-numberfmtw), which differs in spelling from the [user setting](https://learn.microsoft.com/en-us/windows/win32/intl/locale-sgrouping). On Linux, [the grouping flag of printf](https://man7.org/linux/man-pages/man3/printf.3.html) uses `LC_NUMERIC`. Viareto [selects the locale on one thread](https://man7.org/linux/man-pages/man3/uselocale.3.html) for the call and restores the previous one.

### Reading direction

- AppKit has a [layout direction on each view](https://developer.apple.com/documentation/appkit/nsview/userinterfacelayoutdirection). On macOS 27.3 changing the direction of the grid moved a name across its pop-up button. The check boxes and explanations in each row needed the direction on their own stacks as well. On macOS 26.7.3 the [first pictures](https://github.com/stokaro/viareto/actions/runs/52308917392) showed that a check box could move to the right while its square stayed on the left of the title. The [leading position](https://developer.apple.com/documentation/appkit/nscontrol/imageposition) still put the mark on the left in the [same test on macOS 26](https://github.com/stokaro/viareto/actions/runs/52313411043). Viareto sets the physical side on the button after adding it to its window. The [window test](../../apps/viareto/tests/windows.rs) measures the two parts of the [cell](https://developer.apple.com/documentation/appkit/nscell) on the capture machine as well.
- In WinUI, an element inherits [FlowDirection](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.frameworkelement.flowdirection) from its parent. Viareto sets it on the root grid.
- GTK widgets use the [application default](https://docs.gtk.org/gtk4/type_func.Widget.set_default_direction.html) unless they have an [explicit direction](https://docs.gtk.org/gtk4/method.Widget.set_direction.html). This also determines how a container places its children.

## Becoming the default browser

### macOS

- A bundle identifier cannot identify a particular installed copy by itself. When several copies use one identifier, [NSWorkspace.urlForApplication(withBundleIdentifier:)](https://developer.apple.com/documentation/appkit/nsworkspace/urlforapplication%28withbundleidentifier%3A%29) chooses between them. Use the actual path when testing which copy received a link.
- `NSWorkspace.setDefaultApplication(at:toOpenURLsWithScheme:)` (macOS 12 and later) asks the user for consent. The older Launch Services call is deprecated. <https://developer.apple.com/documentation/appkit/nsworkspace/setdefaultapplication(at:toopenurlswithscheme:completion:)>
- Chromium sets http first and https only after the user agreed, because a declined dialog otherwise appears twice. The dialog can open behind the application's window. On macOS 26.4 and later, claiming the HTML type asks a second time. <https://raw.githubusercontent.com/chromium/chromium/main/chrome/browser/shell_integration_mac.mm>
- A router declares http and https in `CFBundleURLTypes`, HTML documents in `CFBundleDocumentTypes` and `NSUserActivityTypeBrowsingWeb` for [Handoff](#handoff-airdrop-and-services-on-macos). Links arrive as a `GetURL` Apple event, which carries the sender's process. <https://raw.githubusercontent.com/johnste/finicky/main/apps/finicky/assets/Info.plist>
- Consent for http makes the app the default one for https and for HTML pages too. XHTML pages (`public.xhtml`) stay with Safari until the user chooses another app for them in the Finder. A page that the Finder opens arrives as a file, and the event names the Finder as its sender. Observed on macOS 15.8.3 and 26.7.3 on 24 December 2026.
- The event that launched the application can arrive before its setup has run; buffer links until startup completes. <https://bugzilla.mozilla.org/show_bug.cgi?id=2036237>
- The `GetURL` event names the sending app when another app opened the link through `NSWorkspace`. A link from the command `open` has no app as its sender. Observed on macOS 27.3 on 22 December 2026.
- A refusal comes as `NSCocoaErrorDomain` 256, "The file couldn't be opened", with `NSOSStatusErrorDomain` -128 as the error under it. After the user agreed to http, macOS has changed https too, and a request for https returns the same error 256 with -54 under it. An error therefore does not say that nothing changed. Observed with an app made for it on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- macOS 27 can hide the image assigned to an `NSMenuItem`. The [preferredImageVisibility](https://developer.apple.com/documentation/appkit/nsmenuitem/preferredimagevisibility) setting defaults to Automatic. In the macOS 27.3 test, the image was 24 points square even when the menu showed only text. The shell asks for Visible on each destination. Earlier systems use the image directly.
- AppKit offers a key together with Command to the window with the keyboard (`performKeyEquivalent:`), then to the main menu, and only then as a normal key press. A panel that reads its keys in `sendEvent:` loses Command+C to the menu when another window of the app can copy something. Observed on the same systems.
- macOS asks one question for http and https together: whether to use Viareto or to keep the present browser. After "Keep" the old browser stays, and no second question comes. After "Use" Viareto is the default for both schemes. Observed on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- Two links that the command `open` sends at the same moment reach one application, each once. That is so while it runs, and also when the links start it. Observed with Viareto as the default browser on the same systems on 24 December 2026.
- When the app that is the default browser is deleted, macOS opens links in Safari again, without a question. Observed on the same systems.
- We found no documented notification for a new default browser. So Viareto asks `NSWorkspace` every five seconds who opens http and https.
- Launch Services did not find an app by its identifier while the bundle was in `/private/tmp`, although `open -a` started it from there. Observed on macOS 27.3 on 22 December 2026.
- Safari asks whether a page may open an app before it follows a link with that app's scheme. The user can allow it for good. Observed on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- Chrome, Edge and Firefox ask before an extension may open `viareto:`, and offer to remember the answer for that extension. macOS then names the browser as the app that sent the link. Observed with Chrome for Testing 159, Edge and Firefox on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- Safari finds a web extension in `Contents/PlugIns` of an application once Launch Services knows the application. The extension must have the sandbox entitlement. Its program can be empty when the extension sends no native messages. Observed on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- Safari ignores an extension without a signature from Apple until the user allows unsigned extensions, which needs the password and lasts until Safari quits. A temporary extension from a folder needs the same. <https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension>
- `safaridriver` loads an extension from a folder without that question, with `POST /session/{id}/webextension`. A session like that opens no other application, not even for a link that the user clicks on a page. Observed with Safari 27.2 on the same systems.
- Google Chrome ignores `--load-extension`. Chrome for Testing and Edge take it when the feature `DisableLoadExtensionCommandLineSwitch` is off. Observed on the same systems.
- When an app that was downloaded starts for the first time, `/usr/bin/open` waits until the user has answered the question of the system. It fails when the user refuses. Observed on macOS 15.8.3 on 23 December 2026.
- The system asks this question once for two starts of the same app that wait at the same time. After a refusal the first `open` fails, and the second one waits without a question on the screen. Viareto therefore starts an app again only after the start before it has ended. Observed with Firefox on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- A [Unix socket address](https://doc.rust-lang.org/std/os/unix/net/struct.SocketAddr.html#method.from_pathname) has a length limit. On 29 December 2026 on macOS 27.3 arm64, a Rust 1.100.1 listener rejected a 108-byte name with the application container and the usual settings path. The [handover test](../../crates/system/src/handover.rs) now sends a click through a shorter path in a temporary home with the same container layout.
- [App Sandbox](https://developer.apple.com/documentation/security/protecting-user-data-with-app-sandbox) rules out using accessibility APIs to control another application. [A command-line helper](https://developer.apple.com/documentation/xcode/embedding-a-helper-tool-in-a-sandboxed-app) that inherits its parent's sandbox takes only the sandbox and inheritance entitlements. A separate extension needs a way to share data, such as an [app group](https://developer.apple.com/documentation/xcode/configuring-app-groups). Checked on December 28, 2026.
- AppKit accepts a starting [directory URL](https://developer.apple.com/documentation/appkit/nssavepanel/directoryurl) while configuring a file panel. It can finish resolving the URL asynchronously. The macOS 27.2 SDK header `AppKit/NSSavePanel.h` distinguishes configuration from the running phase that begins with `beginSheetModalForWindow:completionHandler:`. The [folder trial](../../apps/viareto/tests/windows/folder.rs) sets the directory during configuration and checks the visible panel before confirming it. Only the result from AppKit supplies the selected path.
- [The open panel grants access](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox) to a selected folder. AppKit starts access for URLs from open and save panels. The application must [relinquish access](https://developer.apple.com/documentation/foundation/nsurl/stopaccessingsecurityscopedresource%28%29) on that URL when it finishes. To keep access across launches, the sandboxed app uses [app-scoped bookmarks](https://developer.apple.com/library/archive/documentation/Miscellaneous/Reference/EntitlementKeyReference/Chapters/EnablingAppSandbox.html). Each successful start of access must be balanced by a stop. A [file resource identifier](https://developer.apple.com/documentation/foundation/urlresourcekey/fileresourceidentifierkey) does not persist across system restarts.
- On December 29, 2026, the [macOS 15 Intel test run](https://github.com/stokaro/viareto/actions/runs/52437947816/job/162213726871) failed to save a bookmark. On macOS 27.3 through Rosetta, `codesign -dv` showed that the x86_64 test executable had no signature. All three folder tests failed. An ad hoc signature on a copy let all three pass in three runs. Removing the signature from another copy reproduced the failures. The `ld` manual in Xcode 27.2 describes `-adhoc_codesign` as the default on Apple silicon. The [system crate](../../crates/system/build.rs) requests it for Intel tests with the sandbox feature. The [macOS 15.8.3 sandbox run](https://github.com/stokaro/viareto/actions/runs/52437947816/job/162213575091) reopened a folder in another process and rejected a replacement in the test container.
- On macOS 27.3 arm64, a [test with temporary folders](../../crates/system/src/macos/ffi/bookmarks.rs) found that resolving a bookmark could return a replacement at the original path after the selected directory moved. Comparing the path alone accepted the replacement. Checking the file number and creation time rejected it. A [second process](../../crates/system/src/store.rs) reopened the original grant and read a change made by another local store. These tests run outside App Sandbox with the sandbox feature enabled. The store build still needs a trial with the open panel.
- A sandboxed application cannot pass launch arguments through `NSWorkspace`, so a Mac App Store edition needs another way to pass a profile to a browser. <https://developer.apple.com/documentation/appkit/nsworkspace/openconfiguration/arguments> On macOS 27.3 on December 31, 2026, `NSWorkspace` and `/usr/bin/open` reported a success and the app got no argument. The variables of `OpenConfiguration.environment` did not arrive either.
- A sandboxed application can open a file only with an app that declares its type. Otherwise Launch Services answers -10820, "sandboxed callers only", and does not start the app. The app that gets the file can read it in the container of the sender, and macOS asked nothing. Observed on macOS 27.3 on December 31, 2026.
- [Chromium opens a `crwebloc` file](https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/shortcuts/chrome_webloc_file.h) in the profile that it names. Chrome, Brave, Vivaldi and ungoogled-chromium do, and Edge downloads the file. [The decision](../decisions/mac-browser-profiles.md#what-was-tried) has the versions.
- A sandboxed application can see that a file in the data folder of a browser exists, and cannot read it. After the user had confirmed the folder of Chrome 159 in an open panel, a sandboxed test program read the list of the profiles and their pictures at once, and again after a restart through a read-only bookmark. No switch under Files & Folders had to be changed for that. Observed on macOS 27.3 on December 31, 2026.
- A sandboxed application cannot write to `~/Library/Application Scripts/ID`. After the user has confirmed this folder in an open panel, it can. A script that it saved there ran outside the sandbox with `NSUserUnixTask`, although the file had the attribute `com.apple.quarantine`. Observed on macOS 15.8.3 and 26.7.3 on December 31, 2026.
- An application without the signature of a developer does not open after a download. macOS 15.8.3 shows "“Viareto” Not Opened" for it, with "Done" and "Move to Trash" only. The way around it is **Open Anyway** in System Settings, Privacy & Security. <https://support.apple.com/102445> Seen with an ad-hoc signature and the attribute `com.apple.quarantine`, on a machine of GitHub Actions; **Open Anyway** itself was not tried.

### Windows

- An application cannot make itself the default. The user chooses in Settings. <https://learn.microsoft.com/en-us/windows/win32/shell/default-programs>
- To be offered there, register `Capabilities` (with `ApplicationDescription`, `URLAssociations` for http and https, `FileAssociations`) and name that key under `Software\RegisteredApplications`, with a ProgID per association. Registration under the current user needs no administrator. (same page)
- `ms-settings:defaultapps?registeredAppUser=<name>` opens the application's own page in Settings on current Windows 11. Windows 11 has a "Set default" button there; Windows 10 sets each protocol separately. <https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-default-apps-settings>
- A registration under the current user was written, read back and removed on Windows Server 2022. The registered command took a link through the rules to Firefox 162, and two links at once arrived once each. With a resident application, the started program ended 11 to 66 ms after its start, measured with a release build on Windows Server 2022 in a Hyper-V container.
- On Windows 11 24H2 (arm64) and Windows Server 2025 (x64), a registration under the current user is enough for a page of its own in Default apps, and the link above opens it. One press on "Make Viareto your default browser" there changes http and https together, without another question. After that, links that Windows opened arrived, each once, with the application running and without it, and also two at the same moment. When the registration is removed, Windows keeps the old choice, and at the next link it asks which of the other browsers to use.
- The same press gives Viareto the files `.htm` and `.html`. `.xhtml` and `.xht` stay with Edge, and `.shtml` with no program, until the user gives them to Viareto one by one. Observed on 24 December 2026 on both systems. The Explorer passes the path of the file, and it is the parent of the program that it starts, so the source app is certain.
- The stored choice is protected by a hash and, since February 2024, by a driver that blocks other programs from writing it. Do not try to write it. <https://kolbi.cz/blog/2024/04/03/userchoice-protection-driver-ucpd-sys/>
- `IApplicationAssociationRegistration::QueryCurrentDefault` tells whether Viareto is the default. <https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-iapplicationassociationregistration-querycurrentdefault>
- The choice of the user is below `HKEY_CURRENT_USER\Software\Microsoft\Windows\Shell\Associations\UrlAssociations`, in a key for each scheme. A newer place beside it, `UserChoiceLatest`, had nothing in it on both systems. Viareto only waits for a change below that key with `RegNotifyChangeKeyValue` and then asks `QueryCurrentDefault`, so the layout does not matter to it. Observed on 25 December 2026. <https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regnotifychangekeyvalue>
- Outlook and Teams on Windows have a setting of their own for the browser, and open links in Edge without it, whatever the default browser is. A choice in one of them counts for both. In the classic Outlook it is under File, Options, Advanced, "Open hyperlinks from Outlook in". In the new Outlook it is under Settings, General, Files and links, and in Teams under Settings, Files and links. An administrator can set it with a policy. On a Mac they use the default browser. <https://support.microsoft.com/outlook/web-links-from-outlook-emails-and-teams-chats-open-in-microsoft-edge>, <https://learn.microsoft.com/en-us/outlook/troubleshoot/message-body/view-emails-and-web-links-in-browser> Not tried: neither app was at hand with an account.
- Windows starts the registered command with the link in place of `%1` for every click. Treat the argument as data, never as switches. <https://source.firefox.dev/docs/browser/CommandLineParameters.html>
- A packaged application declares the protocols in its manifest and gets the link as an activation argument. <https://learn.microsoft.com/en-us/windows/apps/develop/launch/handle-uri-activation>

### Linux

- [Qt can terminate the process](https://codebrowser.dev/qt6/qtbase/src/gui/kernel/qguiapplication.cpp.html#1332) if no platform plugin starts. Its [Wayland dispatcher](https://codebrowser.dev/qt6/qtbase/src/plugins/platforms/wayland/qwaylandeventdispatcher.cpp.html) can run the GLib main context. On 28 December 2026 on a nested Plasma 6.6.7 desktop with Qt 6.10.2 on Ubuntu 26.04, Viareto's child process loaded the windows and ran a GLib idle handler. It rejected the offscreen plugin and timed out with `QT_NO_GLIB=1`.
- A desktop entry lists `x-scheme-handler/http` and `x-scheme-handler/https` in `MimeType`. `%u` passes one link, `%U` several. <https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html>
- With `DBusActivatable=true` the desktop calls `org.freedesktop.Application.Open` on the running application, with [an activation token](#the-token-of-a-click) in the platform data. <https://specifications.freedesktop.org/desktop-entry/latest/dbus.html> GLib does not fall back to `Exec` when the call fails. Observed on 23 December 2026 with GLib 2.84 on Debian 13; `kde-open` of KDE 6.3 with Viareto as the browser of `kdeglobals` started the command of the same entry and made no call.
- The session bus starts a service with the variables it got at its own start, plus those that a desktop adds with `UpdateActivationEnvironment`. Without them the service finds no display. A Wayland compositor listens on `wayland-N` in `XDG_RUNTIME_DIR`, an X server on `/tmp/.X11-unix/XN`. A socket whose program crashed stays there and refuses a connection. <https://dbus.freedesktop.org/doc/dbus-specification.html#message-bus-messages>
- Nobody can ask the bus for these variables. Viareto lets it start a small program that writes them to a file. A program that ends without an error and without a name on the bus counts as one that went to the background: `dbus-daemon` 1.16 waits two minutes for it and starts nothing under that name until then. Observed on 24 December 2026.
- Ubuntu 24.04 confines Evince with an AppArmor profile that lists the browsers it may start. A browser that is not on the list does not start, and the user sees no error. The profile allows calls over the session bus. Observed with Evince 46.3 on 24 December 2026.
- A file for a new service counts after `ReloadConfig`, and `ListActivatableNames` then has its name. Observed with `dbus-daemon` 1.16 on 23 December 2026; `dbus-broker` was not tried.
- A type of file comes from an XML file in `mime/packages` of a data folder, and counts after `update-mime-database` has run there. A desktop entry then lists the type in `MimeType` like a scheme. <https://specifications.freedesktop.org/shared-mime-info/latest/>
- The default is the first valid entry in the `mimeapps.list` files, in the order the specification gives. <https://specifications.freedesktop.org/mime-apps/latest/file.html>
- `xdg-settings set default-web-browser` does different things per desktop; on KDE it also writes `kdeglobals`. <https://cgit.freedesktop.org/xdg/xdg-utils/plain/scripts/xdg-settings.in>
- A line of `mimeapps.list` can name several apps, and the next one counts when the entry of the first is gone. So a list with Viareto and the browser from before leads back to that browser when the package is removed. GLib and `xdg-open` do so. Observed on GNOME 51.2 (Fedora 45) and Plasma 6.6.7 (Ubuntu 26.04) on 25 December 2026.
- `xdg-settings` waits four seconds after a change on GNOME, so a change of http and https takes eight. The first change is in the file at once. Observed on the same day.
- On a desktop that it does not know, `xdg-open` reads the command of the entry itself and takes its first word as the program. It does not remove quotes, so it passes over an entry whose program has a character in its path that needs them, such as a space or `~`, and opens the link in the next browser. `xdg-settings get default-web-browser` does not name such an entry either. GLib reads it correctly. Observed on Debian 13 on 22 December 2026 and on Ubuntu 24.04 on 24 December 2026.
- The images of Ubuntu for containers leave the documentation of a package out, except its `copyright`. `/etc/dpkg/dpkg.cfg.d/excludes` says so.
- GTK 4 loads `libGLESv2.so.2` when it draws, and the program ends with signal 6 when the library is missing. Fedora 45 installs GTK without it when weak dependencies are off. Observed on 24 December 2026.
- GTK 4 looks for an icon in the theme of the desktop and in `hicolor`, not in Adwaita, although every distribution installs that with GTK. Breeze has no `web-browser-symbolic` and no `list-drag-handle-symbolic`, and GTK shows the picture of a broken image for them. The name of the theme comes from the portal for settings. When the portal runs and has no settings of GNOME, because `xdg-desktop-portal-gtk` is missing, GTK takes the name `gnome`, a theme that no current system has, and ignores its own `settings.ini`. A picture that is directly in a folder of the search path is found after all themes. Observed with GTK 4.22.4 and Plasma 6.6.7 on Ubuntu 26.04 on 24 December 2026.
- KWin 6.6.7 draws without a graphics card when `KWIN_COMPOSE=Q` is set. KWin 6.8.4 says "Configured compositor not supported by Platform" and draws nothing, but starts programs and passes clicks on. Observed in containers of Ubuntu 26.04 and Fedora 45 on 24 December 2026.
- An `xdg-open` with the entry of Viareto as the default reached Chromium and Firefox through the rules on Debian 13, two links at once included. GNOME Settings 48.4 (Apps, Default Apps) and Plasma System Settings 6.3.4 (Default Applications) list Viareto as a web browser, and show it as the chosen one after `viareto-cli default-browser set`. Observed on 24 December 2026.
- A Flatpak application can be the default browser and start host browsers only with broad permissions, and it cannot set itself as the default from inside the sandbox. <https://github.com/sonnyp/Junction>

## The app a click came from

No system simply tells a browser which app the user clicked in. What was tried on 24 December 2026 is below, with real apps and Viareto as the default browser. "Certain" means that the system named the program that sent the link or started the browser. "Guess" means that only the window in front was known.

| The link comes from | macOS 15.8 and 26.7 | Windows 11 24H2 and Server 2025 | GNOME 48, Wayland | Plasma 5 with systemd, X11 |
| --- | --- | --- | --- | --- |
| Mail client: Thunderbird | certain | certain | certain | certain |
| Chat: Slack | certain | certain, also from a package | not tried | guess |
| Chat: Element, Discord | not tried | certain | not tried | not tried |
| Office: LibreOffice | guess, at times certain | certain | not tried | guess |
| PDF viewer | certain (Preview) | certain (SumatraPDF) | certain (Evince, Okular) | guess (Okular) |
| PDF viewer in a sandbox: Evince | | | not tried | guess (Snap, Flatpak) |
| Text editor | certain (TextEdit) | certain (Notepad) | not tried | not tried |
| File manager, a file with a link | certain | certain | not tried | not tried |
| Terminal, a click | certain (Terminal, iTerm2) | certain | certain (Konsole) | guess (Konsole) |
| Terminal, a command that opens a link | guess | certain | certain | guess |
| Settings of Windows | | guess | | |
| Browser, a page that opens `viareto:` | not tried | certain (Chrome, Edge) | not tried | not tried |
| A program without a window | unknown or a wrong guess | the program itself or the one that started it | unknown | unknown |

Plasma 6.3 on Wayland was tried in a container without systemd. There Plasma starts the browser as its own child, and Okular, Konsole, Evince and Thunderbird were certain. The guesses came from KWin instead of the X server and were right.

### macOS

- The Apple event with the link has the process that sent it. Most apps send it themselves. LibreOffice, scripts and people in a terminal use the command `open`, which has often ended when the event arrives. While it runs, its parents lead to the app.
- `open` brings the default browser to the front before the event arrives, so `frontmostApplication` is Viareto itself then. The app in front before that comes from `NSWorkspaceDidActivateApplicationNotification`.
- The app Mail was not tried, because it opens no message without an account.

### Windows

- A link activation carries no sender. <https://learn.microsoft.com/en-us/windows/apps/develop/launch/handle-uri-activation> But `ShellExecute` starts the browser as a child of the calling program, so the parent process is the sender. That was right for every app above but the settings.
- `LaunchUriAsync` from an app in a container goes through `sihost.exe`, as the settings of Windows do. The desktop starts what `explorer.exe LINK` and a file with a link ask for, so the sender is the file manager then.
- A short command such as `cmd /c start LINK` or `rundll32 url.dll,FileProtocolHandler LINK` still runs when Viareto asks at its own start, and its parents lead to the app. A program that asked half a second later found no parent. The number of a process that has ended can belong to another one, so a parent that is younger than its child is not the parent.
- The window in front was another app in many cases where a program sent a link by itself. It is a guess only.
- `NtQueryInformationProcess` with `ProcessBasicInformation` has the parent in a few microseconds. Microsoft warns that it can change. <https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntqueryinformationprocess> A snapshot of all processes has it too and took 3 to 6 ms.
- A package gives its processes an identity, which `GetApplicationUserModelId` returns. The folder of a packaged app has the version in its name, so the path is no identity.
- What each source said, on both versions of Windows:

  | The link comes from | Parent process | Window in front |
  | --- | --- | --- |
  | SumatraPDF, Thunderbird, LibreOffice, Terminal, Slack, Element, Notepad | the app | the app |
  | Discord, which opened a link by itself | the app | Discord once, the terminal once |
  | A page in Chrome or Edge | the browser | the browser, or a dialog of Windows |
  | A file with a link in the file manager | `explorer.exe` | the desktop, or another app |
  | Settings | `sihost.exe` | the settings |
  | `Start-Process`, `LaunchUriAsync` from PowerShell | PowerShell | another app |
  | A scheduled task without a window | the command that it runs | another app |

- Windows 10 was not tried.

### Linux

- With `DBusActivatable` the caller on the session bus is known. For apps that use GLib it is the app itself, and for `xdg-open` it is `gio`, whose parents lead to the app or to the terminal.
- Plasma starts the command of the desktop entry in both cases. With systemd it starts the command as a service of the user, so the parent is `systemd`, and the control group of the browser has the browser's own name. The app is a guess then, for every app that does not use GLib. Without systemd the parent is the app, or `kde-open`, whose parent `xdg-open` has often ended.
- GLib without the bus leaves no parent, but the browser is still in the control group of the app: `app-gnome-org.example.App-123.scope`, or the service of the app such as `gnome-terminal-server.service`. A snap has a group of its own as well.
- Apps in a Flatpak ask the portal, and apps in a snap ask `snap userd`. Both open the link in their own name.
- The active window is known on X11 (`_NET_ACTIVE_WINDOW`) and on Plasma. KWin runs a script that a program loads over D-Bus, with nothing installed. It answered in 2 to 6 ms. <https://develop.kde.org/docs/plasma/kwin/> GNOME Shell tells it to extensions only, and other compositors were not tried. The process of a window on X11 has the number that it has in its sandbox.
- What each source said. An empty cell was not recorded:

  | The link comes from | Caller on the bus or parent | Control group with systemd | Window in front on X11 or Plasma |
  | --- | --- | --- | --- |
  | Evince, Thunderbird | the app | | the app |
  | Okular, Konsole, Slack on Plasma with systemd | `systemd` | the browser | the app |
  | Okular, Konsole on Plasma without systemd, and on GNOME | the app | | the app |
  | Evince as a snap | `snap userd` | `dbus.service` | the app |
  | Evince as a Flatpak | not the app | not the app | the app |
  | A click in the terminal of GNOME | the terminal | `gnome-terminal-server.service` | |
  | `xdg-open` in the terminal of GNOME | the terminal, behind `gio` and `xdg-open` | `vte-spawn-….scope` | |
  | `xdg-open` in Konsole on Plasma | nobody, `xdg-open` has ended | | the terminal |
  | LibreOffice on Plasma | nobody, `xdg-open` has ended | | the app |
  | A service without a window | `systemd` | the service | |

### What Viareto does with it

- Chrome, Edge and Vivaldi replace their arguments soon after the start: the first one is then the path of their own file with all arguments behind it, such as `/opt/google/chrome/chrome --no-first-run`. The entry names `/usr/bin/google-chrome-stable`, which leads to a script in the same folder. So Viareto also compares the folders, for browsers only, and not for folders such as `/usr/bin`. Observed with Chrome 159, Edge 158 and Vivaldi 8.3 on Ubuntu 24.04 on 27 December 2026. The script of Brave stays as the parent.
- The sender, one of its parents or its control group make the app certain. The window in front makes it a guess. Without either the app is unknown, and the log says why.
- A rule accepts a guess only when the user has allowed that in the rule. A wrong app would send a link to the wrong browser. On Plasma, where most apps are a guess, the editor of a rule says so. On other desktops with Wayland there is no guess, and the editor has no switch for it.
- The KWin script ships as a part of the program and stays loaded only for the question. Viareto has no extension for GNOME Shell: it would have to be installed, reviewed and kept up with every version of GNOME, and the apps that use GLib are certain without it. It would add a guess for apps in a sandbox.
- The look for the app takes less than 5 ms on every system: about 0.1 ms on macOS, 1 to 2 ms on Windows and 2 to 4 ms on Linux with 80 to 140 installed apps, measured with `cargo test --release -p viareto-system --test source -- --nocapture`. A question to KWin comes on top of that when the app is hidden.

Other routers combine the same sources. <https://github.com/psoldunov/wye/blob/HEAD/docs/architecture.md>, <https://github.com/rgdevment/LinkUnbound>, <https://github.com/mortenn/BrowserPicker>


## Who waits for a link

A link can come from a click, from a command that somebody typed, or from a program on its own. No system says which. What was tried on 25 December 2026 is below. In each trial another window had the keyboard and got letters at a steady pace while the link came.

### macOS

- The system brings the default browser to the front for every link, also for one that a program opens, and in most cases does so before the event with the link, by up to 0.1 seconds. The app that was in front gets the keyboard back when Viareto calls `activateWithOptions` on it. Of 72 letters, 71 or 72 reached TextEdit or the program in the terminal. Observed on macOS 15.8.3 and 26.7.3.
- In the [arm64](https://github.com/stokaro/viareto/actions/runs/52643786247/job/162912070528) and [Intel under Rosetta](https://github.com/stokaro/viareto/actions/runs/52643786247/job/162912070544) tests on macOS 15.8.3, a visible nonactivating panel received Escape once and closed. In a separate test, presenting the picker hid Settings. Bringing Settings back gave it the keyboard and sent a single focus loss event to the picker. These tests cover two AppKit windows within the same process. Timing can vary when a different app sends a link.
- An [AppKit tracking area](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/EventOverview/TrackingAreaObjects/TrackingAreaObjects.html) with `activeAlways` receives pointer events even when another app is active. The picker tracks movement and exits inside its own window. It needs no global event monitor.
- On macOS 27.3 the [sample panel](../development.md) sometimes stayed at half opacity for three seconds while the main loop continued to process events. The window animator also left a dismissed panel visible. A [run loop timer](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/Multithreading/RunLoopManagement/RunLoopManagement.html) now sets the window opacity from elapsed time. The first tick after a delay can finish the fade. Reopening cancels the previous timer. The panel [ignores mouse events](https://developer.apple.com/documentation/appkit/nswindow/ignoresmouseevents) throughout dismissal and checks [Reduce Motion](https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshouldreducemotion) in both directions.
- The command `open` that somebody types has ended in most cases when the event arrives on macOS 15, and is still there in most cases on macOS 26. So its process cannot say who started it.
- The time of the last access of a terminal, `/dev/ttysNNN`, is when a program last read a key from it. A typed command starts within two milliseconds after that. An agent has started long before the user types into it. `proc_listpids` with `PROC_TTY_ONLY` has the processes of a terminal, and `e_tpgid` in `proc_bsdinfo` the job that has the keyboard there.
- `login`, which stands between Terminal and the shell, belongs to root. `proc_pidinfo` says nothing about it with `PROC_PIDTBSDINFO`, but has its parent with `PROC_PIDT_SHORTBSDINFO`. Observed on macOS 27.3.
- On macOS 27.3, a local Unix socket still had two readable replies after its peer closed, but clearing its read timeout then returned error 22. In the [browser extension exchange](../../crates/system/src/handover.rs), the client clears the timeout once the app is ready, before it tells the app to proceed. The test `a_fast_answer_survives_the_resident_closing_before_the_first_read` closes the sending end before reading either reply.

### Windows

- `AllowSetForegroundWindow` says nothing about a click. The right to come to the front also came with links that hidden programs opened, on Windows Server 2025 always and on Windows 11 24H2 at times. Only a scheduled task never had it.
- A window that is shown with `AppWindow.ShowWithActivation(false)` leaves the keyboard where it is, and all of the letters reached their window. A click into it gives it the keyboard.
- `AttachConsole` and `GetConsoleWindow` lead from a command to the window of its console. In Windows Terminal that window is not shown, and `GetAncestor` with `GA_ROOTOWNER` returns the one of the terminal. The console of a command that was started with `CREATE_NO_WINDOW` has no window in front. `GetConsoleProcessList` has the shell and everything that runs in it.
- `powershell -Command Start-Process LINK` has often ended when Viareto asks, so a link from it counts as one that nobody clicked.
- NVDA 2026.3 says nothing about a window that opens in the background, nor what the program in it announces. It reads a message that `Shell_NotifyIconW` shows with `NIF_INFO`. Pressing the message sends `NIN_BALLOONUSERCLICK`, and the program may then come to the front. An empty text takes the message away, also from the notification center. While "Do not disturb" is on, Windows does not show it and NVDA does not read it. That is so on a new account.

### Linux

- On X11 a window whose `_NET_WM_USER_TIME` is zero does not get the keyboard when it appears. <https://specifications.freedesktop.org/wm-spec/latest/> Openbox keeps to it.
- On Wayland GNOME Shell, KWin 6.3 and Sway give the keyboard to a new window, with or without a token of the desktop. No protocol for ordinary windows lets one refuse it. A window that is there already does not come to the front without a token.
- `/proc/PID/stat` has the terminal of a process, the job that has the keyboard there, and the time of the start.

## Handoff, AirDrop and services on macOS

- A page from another device comes to the default browser as a user activity of the type `NSUserActivityTypeBrowsingWeb`, which the application has to name in `NSUserActivityTypes`. The address is its `webpageURL`. <https://developer.apple.com/documentation/foundation/nsuseractivitytypebrowsingweb>
- A link from AirDrop opens in the default browser like a clicked one. The event has no mark of its own. Its sender should be `/usr/libexec/sharingd`: this program contains the calls that open a link, and the app for the messages of AirDrop, `AirDropUI.app`, does not. Read in macOS 27.3 on 24 December 2026.
- Handoff and AirDrop have not been tried with two devices ([#167](https://github.com/stokaro/viareto/issues/167)). A test calls the shell with an activity, and another one checks the recognition of the sender.
- A service is an entry of `NSServices` in the property list. Without `NSRequiredContext` the system registers it and does not show it. The app has to be in a folder for applications. <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/SysServices/Articles/properties.html>
- The English defaults of `NSMenuItem` and `NSServiceDescription` are lookup keys for [ServicesMenu.strings](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/SysServices/Articles/properties.html). The service messages that deliver a selection stay the same in every language.
- On macOS 26.7.3 the test editor could show Russian group headings and English service names when only the editor used Russian. After switching the language of the Services agent too, [AppKit offered both Viareto commands in Russian](https://github.com/stokaro/viareto/actions/runs/52471477734/job/162323953252) for the same selected text. Observed on 29 December 2026.
- macOS shows a service when the app offers one of the types in `NSSendTypes`, not all of them. TextEdit and Safari hand over formatted text, so the links behind the words are known. Chrome and Terminal hand over plain text, and only an address that is written out is found. Observed on macOS 15.8.3 and 26.7.3 on 24 December 2026.
- macOS starts the application for a service when it does not run. The error text that a service can return goes to the console only. The system does not say which app asked.

## Share menus

- macOS shows an app in the share menu for its extension of the type `com.apple.share-services` in `Contents/PlugIns`. The extension must have the sandbox entitlement. <https://developer.apple.com/library/archive/documentation/General/Conceptual/ExtensibilityPG/Share.html>
- The principal class has to be a view controller. With a plain object the links arrive, and the app that shares reports "Couldn't communicate with a helper application". With an empty view, and a request that ends at once, no window appears and the app reports success. Its window takes the keyboard again at that moment, also from a panel that has just opened. Observed on macOS 15.8.3 and 26.7.3 on 24 December 2026.
- macOS finds the extension after the first start of the application, not when Launch Services learns of it. It stays off until the user turns it on. Observed on the same systems.
- The extension is not told which app shares. A sandboxed extension can open a link with a given application. The event for that names the extension as its sender. Observed on the same systems.
- KDE Plasma has the library Purpose. A plugin can be a script: `kpackage/Purpose/<id>` in a data folder, with `metadata.json` and `contents/code/main.*`. The app that shares starts the script with `--server`, and the name of a local socket behind it. The socket gives the length of the data on a line, then the data as CBOR, and takes lines of JSON. <https://invent.kde.org/frameworks/purpose>
- KDE's apps ask for plugins of the type `ShareUrl` to share a link, and of the type `Export` to share a file. The menu of Dolphin has those for files. Seen in Purpose 6.13 with Dolphin 25.04, Angelfish 25.04 and Plasma Browser Integration 6.3 on Debian 13 on 24 December 2026.
- Plasma Browser Integration passes the text of `navigator.share` as one more link. <https://invent.kde.org/plasma/plasma-browser-integration/-/blob/master/host/purposeplugin.cpp>
- The app ends the script together with itself: the script is its child. A program that has to stay needs another parent or a group of its own.
- A [Windows share target](https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/integrate-sharesheet-receive) needs a package identity and a manifest declaration. A full MSIX can provide one, as can an identity package for an existing installation. [Desktop packages](https://learn.microsoft.com/en-us/windows/msix/msix-containerization-overview) can run at medium integrity. Having a package identity alone does not imply AppContainer restrictions.
- Windows 11 supports an [unsigned development identity](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package) distinct from a signed one. On December 29, 2026, the [Windows manifest reader](https://learn.microsoft.com/en-us/windows/win32/api/appxpackaging/nf-appxpackaging-iappxfactory-createmanifestreader) on Windows Server Core 2022 (10.0.20348) read the x64 and ARM64 test manifests with their respective architectures, the development identity and version 1.0.1.0. It rejected a copy with an invalid architecture. The trial read the XML without registering an application.
- The Windows share dialog uses [declared formats](https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/integrate-sharesheet-receive) to choose targets. [GetCurrentPackageFullName](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getcurrentpackagefullname) distinguishes the packaged case before the app calls [GetActivatedEventArgs](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.appinstance.getactivatedeventargs), which returns the arguments only once. The Windows manifest reader above also accepted the `WebLink`, `Uri` and `Text` declarations for both architectures on December 29, 2026.
- GNOME, Xfce, Cinnamon and the desktops of wlroots have no share menu for apps.

## Shortcuts and Focus on macOS

- Actions for the Shortcuts app and filters for a Focus need the framework App Intents, which has an interface for Swift only, from macOS 13 on. <https://developer.apple.com/documentation/appintents>
- An [application can host the actions](https://developer.apple.com/videos/play/wwdc2022/10032/) itself. Its [Focus filter](https://developer.apple.com/documentation/appintents/defining-your-app-s-focus-filter) uses the same framework. [Weak linking](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPFrameworks/Concepts/WeakLinking.html) permits an application to link a framework newer than its deployment target. Code that needs the framework must check its availability.
- In [#384](https://github.com/stokaro/viareto/pull/384), with Xcode 27.2 on macOS 27.3 arm64 on December 29, 2026, the [sandbox build](../development.md#try-the-macos-sandbox) generated metadata for ten actions, a Focus filter and two entities in the application. `otool -l` showed a weak App Intents dependency and `vtool -show-build` showed a 12.0 minimum in both the arm64 and x86_64 executables. The metadata specified 13 for all thirteen types. These checks do not establish that the program starts on macOS 12 or that the system registers a store build.
- After the [store minimum changed](../decisions/editions.md) on the same day, the [sandbox checks](../../xtask/src/verify-sandbox.sh) found a 13.0 minimum in the application, its CLI and both extensions on arm64 and x86_64. The three bundles declared the same [minimum system version](https://developer.apple.com/documentation/bundleresources/information-property-list/lsminimumsystemversion). Only the application linked App Intents, now as a required framework. All thirteen types still specified macOS 13. The checks read the binaries and their metadata on macOS 27.3. They leave launch and system registration on macOS 13 unverified.
- An extension with them has the type `com.apple.appintents-extension` and is in `Contents/Extensions` of the application. Its program starts in `_NSExtensionMain`. With the entry point that the compiler makes, it ends at once. Observed on macOS 15.8.3 and 26.7.3 on 24 December 2026.
- macOS reads the actions from `Metadata.appintents` in the extension and not from the program. `appintentsmetadataprocessor` of Xcode makes it from the constants that the Swift compiler writes with `-emit-const-values-path`. It needs no project of Xcode, but whole paths for the source files. Observed with Xcode 16.4, 26.6 and 27.2.
- Xcode can [extract the localizable strings](https://developer.apple.com/documentation/xcode/build-settings-reference) from the Swift sources. With Xcode 27.2, `swiftc -emit-localized-strings` supplied the action labels and `appintentsmetadataprocessor --stringsdata-file` added the parameter summaries. The extension ships the results in `Localizable.strings`. The [system context of an intent](https://developer.apple.com/documentation/appintents/intentsystemcontext/locale) can have its own locale.
- On macOS 27.3 on December 29, 2026 a test host with English and Russian support looked up 4 service strings in the application and 62 strings in the extension through Foundation. It selected Russian with `ru-RU`, English with `en` or `hi-IN`. This checks the resources independently of the Shortcuts editor.
- macOS does not start such an extension without the sandbox. The sandbox refuses a connection to a socket, also when an exception gives access to its folder, and also with the right to use the network. `com.apple.security.temporary-exception.sbpl` with a rule for this socket allows it. The rule is in `/System/Library/Sandbox/Profiles/application.sb`; Apple does not document it, and the App Store does not take such an exception. Observed on the same systems.
- macOS 26 does not give an extension the description of its own entities when its signature names no team. The log of `linkd` says "Unable to get teamId" and "requiresValidatedBundle", the extension says that the type "is not a registered AppEntity identifier", the parameter is empty, and Shortcuts asks for it at every run. A parameter with text and a list of options does not need the description, and neither does an entity as a result. macOS 15 does not ask for the team. Observed on macOS 26.7.3 and 15.8.3 on 24 December 2026 with builds that no developer signed. Nobody has tried a signed one yet.
- Shortcuts hands a list of links over to a parameter of the type `[URL]` as a single link, with the links joined by `%0A`. A parameter of the type `[String]` gets them on lines of one text. Observed on the same systems.
- macOS asks at the first run of a shortcut whether it may run actions from the application, and in the same way before a shortcut changes a Focus filter. Observed on the same systems.
- macOS runs the filter with its values when the Focus begins, and with empty ones when it ends. <https://developer.apple.com/documentation/appintents/setfocusfilterintent>

## Focus sessions on Windows

- `Windows.UI.Shell.FocusSessionManager` tells whether a focus session is on and reports each change. It is there from build 23504 of Windows 11 on, and `IsSupported` says whether this Windows has it. <https://learn.microsoft.com/en-us/uwp/api/windows.ui.shell.focussessionmanager>
- Reading the state is open to every program. Starting and ending a session are "limited access features", which Microsoft allows for single apps. Viareto only reads. <https://learn.microsoft.com/en-us/uwp/api/windows.ui.shell.focussessionmanager.trystartfocussession>
- Windows starts no program when a session begins, so Viareto has to run to notice it. When it starts during a session, it reads the state first.
- "Do not disturb" alone is no session. It was on while the mode of the session stayed off.
- Tried on 26 December 2026 on GitHub runners with Windows 11 (build 26200, arm64) and Windows Server 2025 (build 26100, x64), with "Focus" and "End session" in the calendar of the taskbar. Viareto noticed the start and the end, and it read the state when it started during a session.

### App windows of a page

`--app=<link>` is a switch of Chromium that opens a page in a window without tabs and an address bar. A page in such a window has the display mode `standalone`, and a server on the same machine got the address of each one unchanged. Every browser was tried closed and running, on 27 December 2026.

| Browser | macOS 15 | Windows Server 2025 | Linux |
| --- | --- | --- | --- |
| Chrome | yes | yes | yes, Ubuntu 24.04 |
| Edge | yes | yes | yes, Ubuntu 24.04 |
| Brave | yes | yes | yes, Ubuntu 24.04 |
| Vivaldi | yes | yes | yes, Ubuntu 24.04 |
| Chromium | yes, ungoogled-chromium | not tried | yes, 156 from Debian 13 |
| Helium, Comet | yes | not tried | not tried |
| Opera | the page does not open | the page does not open, and the program ends with the status 24 | it did not start on the runner |
| Opera GX, Whale | the page does not open | not tried | not tried |
| Yandex Browser | it opened no page after its first start, with and without the switch | not tried | not tried |

- A browser that does not know the switch opens another window or nothing, and says nothing about it. So Viareto has app windows only for the browsers with a "yes", and for their beta and developer editions, which are built from the same code.
- Chrome and Edge on Linux ran without their sandbox, because the runner does not allow it to programs that are not in its list.
- `--window-size=640,480` beside the switch changed nothing in any of them. The window had the size from the last time.
- `--new-window` and the link reached Firefox as arguments of the user on all three systems.

## Browsers and profiles

- Installed browsers: Launch Services handlers of https on macOS; registered browsers in the registry on Windows, those from packages included; desktop entries that handle https on Linux, including the Flatpak and Snap export folders. An entry can be for some desktops only (`OnlyShowIn`, `NotShowIn`), and Viareto leaves it out elsewhere. The snap of Chromium has one for `UbuntuFrame` that starts `/usr/bin/false`. <https://specifications.freedesktop.org/desktop-entry/latest/recognized-keys.html>
- Chromium family: the `Local State` file in the user data folder maps each profile folder to its name and picture. `--profile-directory=<folder>` selects a profile, `--incognito` a private window, `--new-window` a new window. <https://raw.githubusercontent.com/chromium/chromium/main/chrome/common/chrome_switches.h>, <https://chromium.googlesource.com/chromium/src/+/main/docs/user_data_dir.md>
- Firefox family: classic profiles are in `profiles.ini` and take `-P <name>`; profile groups since Firefox 138 are in a SQLite file per group. `--profile <folder>` selects either kind. `--private-window` and `--new-window` exist. <https://firefox-source-docs.mozilla.org/toolkit/profile/>, <https://source.firefox.dev/docs/browser/CommandLineParameters.html>
- A profile in `profiles.ini` with a `StoreID` stands for a group. The members are in the table `Profiles` of `Profile Groups/<StoreID>.sqlite`, with paths relative to Firefox's data folder, separated by backslashes on Windows. A picture of the user's is a file in `Profile Groups/avatars`. The database has a write-ahead log, so the newest changes can be in the `-wal` file only. <https://github.com/mozilla-firefox/firefox/tree/main/browser/components/profiles>, <https://github.com/mozilla-firefox/firefox/blob/main/toolkit/profile/ProfilesDatastoreService.sys.mjs>; verified with Firefox ESR 153.
- The containers of a Firefox profile are in its `containers.json`. ESR 153 writes version 6 of the file, and 162, 163 beta and 164 Nightly write version 9. The first four containers have a key for their translated name in the old one (`l10nId`) and nothing in the new one, until the user changes the name. Entries with `public: false` belong to Firefox. Read from files of these versions on 27 December 2026.
- The permissions that the user has given an extension of Firefox are in `extension-preferences.json`, at once and not only when Firefox ends. Nightly has them in `extension-store-permissions/data.safe.bin`. `extensions.json` says whether an extension is switched on. Observed on the same day.
- An extension opens a tab in a container with the permission `cookies` alone. When `privacy.userContext.enabled` is off, `tabs.create` fails with "Contextual identities are currently disabled". Observed on the same day.
- Firefox takes `ext+NAME:` on the command line and shows the page of the extension that has registered the scheme, without a question, whether it runs or not. A link on a web page asks the user first. Without such an extension it searches the web for the address. Observed on the same day.
- LibreWolf 162, Floorp 12.21.6 and Zen 1.28b look for the program of an extension in `~/.mozilla/native-messaging-hosts` on Linux, as Firefox does. LibreWolf looks in `~/.librewolf/native-messaging-hosts` as well. Observed on 27 December 2026.
- A link from outside opens in the container where Firefox has tabs of the same site. `browser.link.force_default_user_context_id_for_external_opens` turns that off. <https://bugzilla.mozilla.org/show_bug.cgi?id=1874599>
- On its first start Firefox also creates a profile named `default` that it does not use. It has no `prefs.js`.
- Firefox, Developer Edition and Nightly share one data folder. `LastPlatformDir` in a profile's `compatibility.ini` names the installation that used it last.
- On macOS, Firefox Beta is built with the branding of the release, so both have the name Firefox and the identity `org.mozilla.firefox`. macOS and Viareto take two installed copies for one browser, and the one that macOS prefers opens. Developer Edition and Nightly have identities of their own. <https://github.com/mozilla-firefox/firefox/blob/main/browser/config/mozconfigs/macosx64/beta>, <https://github.com/mozilla-firefox/firefox/blob/main/browser/config/mozconfigs/macosx64/devedition>
- Firefox ESR 153 on Debian 13 keeps its data in `~/.config/mozilla/firefox` when it is new there. `~/.mozilla/firefox` is the older place.
- Data folders: Chromium's own list has those of Chrome and Chromium. The folders of the other browsers on macOS come from their Homebrew casks. <https://github.com/Homebrew/homebrew-cask> The table below says which ones were compared with an installation.
- The names and folders in the [list of browsers](../settings.md#browsers-of-your-own) come from installations on new GitHub runners with macOS 15 and 26, Windows Server 2025 and Ubuntu 24.04 on 26 December 2026. Each entry has the version. Some entries began as copies from [Browsers](../../THIRD_PARTY_NOTICES.md#source-and-data-from-other-projects).
- Zen and Floorp register on Windows under the name of Firefox: `Firefox-F0DC299D809B9700` with `zen.exe`, `Firefox-22EB8429C9C8096C` with `floorp.exe`. The number comes from the folder of the installation. LibreWolf, Waterfox and Mullvad Browser have names of their own. So the program decides which browser it is. Zen and its test edition Twilight share one folder. Observed on the same day with Zen 1.28b and 1.29t and Floorp 12.21.6.
- Ungoogled-chromium uses the folder of Chromium on all three systems, and its name on Windows. The Snapshot edition of Vivaldi shares both with Vivaldi on Windows, and has its own folder on Linux. Observed on the same day.
- LibreWolf 162 for macOS has the identity `net.librewolf.librewolf`, and its folder is `librewolf` in small letters. Zen's folder is `zen`. The difference counts on a disk that tells small and capital letters apart.
- Pale Moon 35.1.1 on Windows gives a link to the Pale Moon that runs, and its second process ends with the status 1. The link opens in the profile that is open, also when the command names another one. On macOS a second copy starts with the other profile. Observed on Windows Server 2025 and macOS 15.8.3 on 26 December 2026.
- Two profiles in each browser, and links for both, with the browser closed and running, on GitHub runners on 24 December 2026. The history of each profile had its own links, and none had the link of the private window:

  | Browser | macOS 15.8.3 and 26.7.3 | Windows Server 2025 | Ubuntu 24.04 |
  | --- | --- | --- | --- |
  | Chrome 159 | yes | yes | package |
  | Edge 159 | yes | yes | package |
  | Brave | yes | yes | Snap |
  | Vivaldi | yes | yes | Snap |
  | Chromium 159 | not tried | yes | Snap, Flatpak |
  | Firefox 162 | yes | yes | package, Snap, Flatpak |

  The same with the browsers made from these two, on 26 December 2026. The ones on Ubuntu were Flatpaks:

  | Browser | macOS 15.8.3 | Windows Server 2025 | Ubuntu 24.04 |
  | --- | --- | --- | --- |
  | Firefox Developer Edition 163 | yes | yes | not tried |
  | Zen, Floorp, LibreWolf 162, Waterfox | yes | yes | yes |
  | FireDragon 13 | does not exist | does not exist | yes |
  | Helium 0.23 | yes | yes | not tried |
  | Ulaa 159 | yes | yes | yes |
  | Yandex Browser 26 | yes | the second profile, after its welcome | yes |
  | Vivaldi Snapshot 8.4 | one profile | not tried | not tried |
  | Thorium 159, Cốc Cốc 120 | not tried | yes | not tried |
  | Ungoogled-chromium 159, Ecosia Browser 156 | not tried | not tried | yes |

  Comet, Whale, Aloha and Brave Origin showed a welcome or a page for their purchase, and no link opened in a profile before that. Yandex Browser on Windows asks for a search engine first. The links that came before the answer were tabs at its next start. Their profiles are in the list. The other test editions were installed, to see their names and folders, and not tried with links.
- A new Chrome, Edge or Vivaldi shows its own welcome first, and a link did not open while the welcome was there. Observed on all three systems on 24 December 2026. Vivaldi 8.3 on macOS 26.7.3 forgets that link and shows the page once for each profile. The next link opens. Observed on December 31, 2026.
- Vivaldi can change the name of a profile back by itself. The folder stays, so the profile is found under both names.
- Opera 143 writes profiles into its `Local State` when it starts with `--profile-directory`. Viareto shows none, as the reference does.
- Both formats are internal to the browsers. Parse them tolerantly, test against real files, and fall back to the browser without a profile.
- Safari has no command line and no form of a link for a profile. A link from another app opens in the main window of Safari, so in the profile of that window, unless the user has set "Open Links With Profile" for the site. <https://support.apple.com/en-us/105100> Its menu and its windows have identifiers for assistive programs that name the profile and do not change with the language. [The decision about them](../decisions/safari-profiles.md) has what was observed with Safari 27.2 on macOS 15.8.3, 26.7.3 and 27.0.1 on 27 December 2026. `SafariTabs.db` in `~/Library/Containers/com.apple.Safari/Data/Library/Safari` has the profiles as rows of `bookmarks` with the subtype 2: the name in `title`, an identity in `external_uuid`, and the symbol in the property list `extra_attributes`. macOS shows this folder only to programs with Full Disk Access.
- A browser on macOS declares HTML documents and the Handoff activity `NSUserActivityTypeBrowsingWeb` besides https. Safari, Firefox, Chrome and Opera declare both. iTerm2 declares https and HTML documents, ChatGPT https and Handoff, kitty only https. Observed in the installed applications on macOS 27.3 on 22 December 2026.
- macOS 27.3 refuses a program in a terminal the data folders of Chrome 159 and Firefox 162 with "Operation not permitted", and not that of Opera 136. The system log names the system policy, not a sandbox of the terminal. Viareto will need the user's permission for the first two. Which permission it is, and whether macOS asks for it by itself, needs a run of the packaged application.
- `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` opens Full Disk Access in System Settings on macOS 15.8.3 and 26.7.3, seen on GitHub runners. On macOS 27.3 it stops at Privacy & Security. [Apple's release notes](https://developer.apple.com/documentation/macos-release-notes/macos-27_3-release-notes) list the removal of this direct link (194595765). The user can [grant access to specific folders](https://support.apple.com/149699).
- For browser profiles Viareto uses `x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders`. On December 30, 2026, clicking “Files & Folders…” in the installed app on macOS 27.3 opened that page directly. Viareto appeared in the list. Selecting the row only highlighted it. Clicking ⓘ beside it showed separate switches for Firefox and Google Chrome. Firefox and Firefox Developer Edition use the same profile folder and shared a single switch. Safari's menu has a separate permission.
- On macOS 27.3 a previous build's [code requirement](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements) caused both browser grants to turn off when the app started. On December 30, 2026, the two switches were on in System Settings before the launch. The privacy service then reported a code mismatch for `SystemPolicyAppDataDetailed` and denied both directories. After a [reset limited to that service and this app](../development.md#browser-access-after-a-mac-build-change), the new identity check passed. The two grants still require the user's consent.
- An app that a browser made from a web page opens only links of its own site. On macOS, Safari gives such an app an identity that begins with `com.apple.Safari.WebApp`. Apple does not document this; it was observed by others. <https://eclecticlight.co/2023/10/05/how-do-sonomas-web-apps-work/>, <https://dev.to/tomayac/web-apps-on-macos-sonoma-14-beta-83i> Chromium writes the address of the page as `CrAppModeShortcutURL` into the app's `Info.plist`. <https://chromium.googlesource.com/chromium/src/+/main/chrome/common/mac/app_mode_common.mm> On Linux the command of the desktop entry has `--app-id=`. On Windows the shortcut in the start menu has it. Viareto recognizes these signs.
- Chromium 156 on Debian 13 opens the first page of a web app when a link follows `--app-id=` as an argument of its own, so the link is lost. The link has to be the value of `--app-launch-url-for-shortcuts-menu-item`, one for each start. A page of the same site that is outside of the app opens in a window of the app. For a link of another site the first page of the app opens, and the desktop entry does not say which site the app belongs to. Observed with an app that a policy installed, on 23 December 2026. <https://chromium.googlesource.com/chromium/src/+/main/chrome/common/chrome_switches.cc>
- A web app of Chrome or Edge on macOS is a small bundle in `~/Applications`. It asks its browser for the first page and drops the link it got, so the browser itself has to take the link: `open -n -a "Google Chrome" --args --profile-directory=… --app-id=… --app-launch-url-for-shortcuts-menu-item=…`. The bundle names the browser (`CrBundleIdentifier`), the app (`CrAppModeShortcutID`) and the data folder (`CrAppModeUserDataDir`). The profiles that have the app are in `app_shims` of the file `Local State` there. A page of the same origin opens in a window of the app. For a link of another origin the first page would open, so Viareto refuses such a link. Observed with Chrome 159 and Edge 159 on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- A web app that Safari made with Add to Dock takes its links itself. A page of the app opens in its window. For a link of another site the page opens in Safari, not in the default browser. Observed on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- A web app of Chrome or Edge on Windows is a shortcut to `chrome_proxy.exe` or `msedge_proxy.exe` with `--profile-directory=` and `--app-id=`. It registers for no links. The folder of all apps (`shell:AppsFolder`) lists it under the identity that the shortcut has for the task bar, such as `Chrome._crx_…`. That identity has only a part of the app's own, so the arguments have to be read: `System.Link.Arguments` and `System.Link.TargetParsingPath` have them. <https://learn.microsoft.com/en-us/windows/win32/properties/props-system-link-arguments>
- With the arguments of the shortcut and `--app-launch-url-for-shortcuts-menu-item=…`, the page opens in a window of the app, with the browser closed or running. Edge also writes the first page into the shortcut (`--app-url=`), so Viareto refuses a link of another site there. Chrome does not, and shows the first page for such a link. After the first start of Edge that installed the app, Edge showed the first page for about 40 seconds, whatever link it got. After later starts it did not. Observed with Chrome 159 and Edge 159 on Windows Server 2025 and Windows 11 on 23 December 2026.
- An app from a package registers on Windows like other apps, but the name of its registration begins with `AppX` and is not the same on two computers. The class for https has the identity of the app in `Application\AppUserModelID` and an ordinary command. The identity has the family name of the package, which stays the same in every version. <https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/package-identity-overview> The keys are not documented. They were read with the package of Firefox 162 on Windows 11 24H2 (arm64) and Windows Server 2025 (x64).
- Firefox has two packages for each channel: `Mozilla.Firefox` in the Microsoft Store and `Mozilla.MozillaFirefox` on Mozilla's server, with `Beta`, `Devedition` or `Nightly` after the name. Only the second one was tried. <https://github.com/mozilla-firefox/firefox/blob/main/taskcluster/kinds/repackage-msix/kind.yml>
- New files of a packaged app are in `%LOCALAPPDATA%\Packages\<family name>\LocalCache\Roaming` or `…\Local`, and the app finds them in the usual folder. Files that were in the usual folder before are changed there. So the packaged Firefox has profiles of its own when it was the first Firefox, and shares them otherwise. Its command line takes a profile by the usual path. <https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes>
- Internet Explorer stays registered as a browser on Windows and no longer starts, so it is left out. <https://learn.microsoft.com/en-us/lifecycle/announcements/internet-explorer-11-end-of-support-windows-10>

## Starting a browser

- On macOS 27.3 arm64 on December 29, 2026, the [web application test](../../crates/system/tests/launch.rs) registered a browser and a web app with `lsregister -f` under `/private/tmp`. Looking up the web app by identifier returned no application, even though registration had exited successfully. Moving only the test bundles to a directory under the checkout's `target` made the lookup work in both the ordinary and sandbox configurations.
- macOS: `/usr/bin/open -a <bundle> <link>...` hands all links to the application in one launch, and `-g` leaves it in the background. Arguments only reach a process that starts, so `open -n -a <bundle> --args ...` starts a second one with them; Chromium- and Firefox-family browsers hand the arguments to the first one. Arguments and events were verified with test applications on macOS 27.3, and the hand-over of a private window with Chrome, Edge and Firefox on macOS 15.8.3 and 26.7.3.
- After each `open -n` the Dock keeps one more icon of the browser, also when the browser has ended. A start of the program without Launch Services has the same effect. `LSOpenApplication` with the flags for a new instance and against the recent items leaves no icon, and so does `NSWorkspace`, which needs AppKit. Observed with Chrome, Chrome for Testing, Edge and Firefox on macOS 15.8.3 and 26.7.3 on 23 December 2026.
- `LSOpenApplication` reports success when the user refuses to open a downloaded app for the first time. While the system asks, the process of the app exists and `ps` shows it as stopped. Viareto uses this function only for a browser that runs, and `open` otherwise. Observed on the same systems.
- A second Firefox brings the first one to the front, also with `open -g`. Links that arrive as events leave it in the background. Observed with a private window on the same systems.
- `open` escapes characters a link may not contain, and a percent sign that starts no escape: `%u` arrives as `%25u`. Escapes that are in the link stay as they are. Verified on macOS 27.3. On macOS 15.8.3 they do not stay in a link that has such a character: with a `|` beside it, `%20` arrived as `%2520`, which is another address. Observed on 23 December 2026; nobody tried macOS 26. So Viareto escapes these characters itself, and `open` has nothing left to change.
- Edge on macOS that has never run shows a window with its terms first. The link that started it did not open, not even after the next link had opened a window. Observed without Viareto, with `open -a`, on macOS 15.8.3 on 26 December 2026.
- Linux: Chromium from Debian 13 opened a link, two links at once, a private window and a new window under X11, and a local server got every address unchanged. The history of each profile shows that links went to the chosen profile of Chromium 156 and Firefox ESR 153, whether the browser was closed, open in that profile or open in another one. All on 22 December 2026, without a desktop environment and without Wayland.
- Linux: a second Firefox hands its links to the first one over the session bus. Without a bus it says that Firefox is already running, and the links are lost. Every desktop session has a bus.
- When a Firefox profile group asks at each start which profile to use, it also asks for a link that comes without a profile.
- Firefox that already runs opens several links from one command in a new window. With `--new-tab` before each link they become tabs of the current window, but a Firefox started that way showed only an empty tab. Viareto passes plain links.
- Chromium and Firefox that already run open a new window when they are started without a link. So Viareto looks for an open window first and brings it to the front. On Windows it compares the program of each window with the one of the browser. Under X11 it compares `WM_CLASS` with `StartupWMClass` of the desktop entry and sends `_NET_ACTIVE_WINDOW` to the window manager. Firefox ESR 153 and Chromium 156 came back from a minimized window that way under openbox. <https://specifications.freedesktop.org/wm-spec/latest/> Wayland shows a program no windows but its own, so a new window opens there. A private window is always a new one, and so is a window for a profile, because no window says which profile it belongs to.
- Windows: a program gets its arguments as one line of text and splits it itself. Links with quotes, backslashes, `%PATH%`, `^` and `|` arrived unchanged in a test program on Windows Server 2022. Firefox 162 got ordinary links, a private window, a new window and links for two profiles there, closed and running; the history of each profile has its own links. Chrome 159 was found and not opened: it does not start on Server Core, which has no Media Foundation and no Direct3D.
- Firefox without a window (`MOZ_HEADLESS`) takes no links from a second process on Windows, so an automatic check needs a window session.

## Starting at login

- macOS: `SMAppService.mainApp` puts the bundle that asks on the list of login items, from macOS 13. The user sees it in System Settings, under General, Login Items, and can switch it off there; the status is then "requires approval", and only the user can change that. <https://developer.apple.com/documentation/servicemanagement/smappservice> A program that never asked has the status "not found", and so does one without a bundle. Observed on macOS 27.3 with a test program. Registering was not tried, because it changes the list of the Mac it runs on.
- Windows: the user's key `Software\Microsoft\Windows\CurrentVersion\Run` has a command for each program, of at most 260 characters. <https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys> What Task Manager and Settings switch off stands in `Explorer\StartupApproved\Run` beside it, as 12 bytes. Microsoft does not document the format. According to people who examined it, the first byte is 2 or 6 for an entry that is on and 3 for one that is off. <https://windowsir.blogspot.com/2022/07/does-autostart-really-mean-autostart.html> Viareto reads it and never writes it.
- Linux: a desktop entry in `$XDG_CONFIG_HOME/autostart`. `Hidden=true` switches it off. <https://specifications.freedesktop.org/autostart/latest/> GNOME's tools write `X-GNOME-Autostart-enabled=false` instead. A sandbox has to ask the Background portal. <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Background.html> The portal cannot be asked what it did before. Observed on 24 December 2026 with a Flatpak on Ubuntu 24.04, version 1.18 of the portal and the one of GNOME 46: `RequestBackground` with `autostart` wrote an entry with `flatpak run --command=… com.stokaro.viareto --resident` into the autostart folder of the user, without a question, and took it away again. When the user has forbidden the app to run in the background, the answer is "canceled" and there is no entry.

## The title of a window

On 28 December 2026 I checked the Russian names in the system resources of macOS 27.3. In `SecurityPrivacyExtension.appex`, the Russian table of `Localizable.loctable` has “Обход защиты системы и приложений” for `ACCESSIBILITY` and “Универсальный доступ” for `ACCESSIBILITY_APPS`. The former is the permission Viareto needs. The names on earlier versions were not checked in Russian.

- macOS: the accessibility interface gives `AXTitle` of the `AXFocusedWindow` of a process. The user has to allow it under Privacy & Security, and `AXIsProcessTrustedWithOptions` with the prompt opens the question. <https://developer.apple.com/documentation/applicationservices/1459186-axisprocesstrustedwithoptions> The page there is "Accessibility" up to macOS 26, "Device Control and Data Access" from 27.0 to 27.2, and "System & App Protection Override" from 27.3 on, where "Accessibility" is only for assistive apps with an entitlement and the user can limit the permission to chosen apps. <https://tidbits.com/2026/12/08/macos-27-3-makes-powerful-app-permissions-scarier-and-more-confusing/> The name of 27.3 is in the texts of the system's own settings (`ACCESSIBILITY` in `SecurityPrivacyExtension.appex`), read on 27 December 2026. What the question looks like on 27.3, and what the interface answers for an app that was not chosen, was not tried. The other way, `kCGWindowName` of `CGWindowListCopyWindowInfo`, wants the permission for screen recording since macOS 10.15, which allows far more. <https://developer.apple.com/videos/play/wwdc2019/701/> A program that is started from a terminal has the permission of the terminal, so `viareto-cli` cannot say whether the application has it.
- Windows: `GetWindowTextW` gives the title of a window of another process without a permission and without waiting for that process. <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowtextw>
- X11: `_NET_WM_NAME` of the window in `_NET_ACTIVE_WINDOW`, and `WM_NAME` in Latin-1 for old programs. <https://specifications.freedesktop.org/wm-spec/latest/> KWin has it as the `caption` of the active window for its scripts, also on Wayland. <https://develop.kde.org/docs/plasma/kwin/api/> No protocol gives it to an ordinary program on the other Wayland desktops.
- Observed on 26 December 2026 with a rule for a title and an app that has one or two windows. Windows Server 2025 and Windows 11 on Arm, macOS 15.8 and 26.7, X11 with Openbox, and Plasma 6 on Wayland gave the title of the window that had the focus, and a click in TextEdit on macOS was matched by the name of the document. Without the permission macOS gave none, and the link opened in the primary browser.

## Which browser runs, and which was in front

- macOS, windows: `CGWindowListCopyWindowInfo` lists the windows of all programs with the owner, the layer and the bounds, without a permission. Only the title needs one. <https://developer.apple.com/documentation/coregraphics/cgwindowlistcopywindowinfo(_:_:)> A window of the user is on layer 0. One that is minimized, hidden or in another space is in the list and not on the screen. A browser without a window has entries of its own there, all of them off the screen: strips with the height of the menu bar, single points, and in Firefox a square of 500 points at the left edge. Viareto leaves these out by their size. Observed on 26 December 2026 with Safari, Chrome, Edge and Firefox on macOS 15.8.3 and 26.7.3: an open, a minimized and a hidden window were found in each case. On macOS 15 a window left the list when it was closed. On macOS 26 the closed window of Safari and Chrome stayed in it, and so did the one of a small AppKit program. Nothing in the list tells it from a hidden one, so such a browser counts as running there until it quits.
- macOS, front: `NSWorkspace` reports each app that comes to the front. <https://developer.apple.com/documentation/appkit/nsworkspace/didactivateapplicationnotification>
- Windows: `EnumWindows` lists the windows, and one of the user is visible, has a title and no owner. A minimized window is visible in this sense. `SetWinEventHook` with `EVENT_SYSTEM_FOREGROUND` reports each window that comes to the front, to a thread with a message loop and without code in other programs. <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook> Edge starts with Windows and has processes without a window then, so a process says nothing about use. <https://support.microsoft.com/en-us/topic/get-help-with-startup-boost-ebef73ed-5c72-462f-8726-512782c5e442> Observed on 26 December 2026 on Windows 11 24H2: Edge had eight processes and no window after `--no-startup-window --win-session-start`.
- X11: `_NET_CLIENT_LIST_STACKING` has the windows, and a change of `_NET_ACTIVE_WINDOW` of the root window is an event. <https://specifications.freedesktop.org/wm-spec/latest/> `WM_CLASS` names the app.
- Wayland: `wlr-foreign-toplevel-management` lists the windows with the identity of the app, and says which one is activated. <https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1> Sway, labwc and niri have it. KWin does not give it to ordinary programs, but its scripts know the windows and hear `windowActivated`. <https://develop.kde.org/docs/plasma/kwin/api/> A script cannot send a list of texts over D-Bus: `callDBus` makes a list of values of any type from it, which a method that wants texts refuses. Mutter tells neither to a program.
- Observed on 26 December 2026 with two test browsers and links for both kinds, with no window, one, two, a change of the order, a window of another app in front, and all closed again: macOS 15.8 and 26.7, Windows Server 2025 and Windows 11, X11 with Openbox, KWin 6.3 and 6.8, Sway 1.12, labwc 0.20 and niri 26.04 gave the right browser each time. GNOME under Wayland gave none, and the link went to the place for that case.

## Held keys and the locked screen

- macOS: `CGEventSourceFlagsState` returns the modifier keys without a permission. The event of a link has no keys. A keyboard can report Fn as a key without the flag for it, so Viareto also asks `CGEventSourceKeyState` for the key 0x3F. The session dictionary has the undocumented key `CGSSessionScreenIsLocked` while the screen is locked; observed on macOS 27.3. On the same version `CGEventSourceKeyState` once waited forever for a lock inside SkyLight (`CGSEventSourceForID`, then `CGSEventSourceShutdown`), on 27 December 2026 with a load average of about 900. No other thread of the process was in that code. So Viareto asks on a thread of its own and waits half a second at most.
- Windows: `GetAsyncKeyState` returns the keys, and `WTSQuerySessionInformation` with `WTSSessionInfoEx` the lock state. The Fn key is handled by the keyboard and never reaches Windows.
- Linux: an X server returns the modifiers with the pointer's position. Under Wayland an application only sees keys while its own window has the focus. <https://wayland.app/protocols/wayland#wl_keyboard> The login manager knows the lock state as `LockedHint`, if the desktop sets it. <https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html>
- The key for the alternative browser is Fn on macOS, as in the reference. On Windows and Linux it is Shift, because the other keys are taken. Word and Outlook open a link only with Ctrl held, so with Ctrl every link from there would go to the alternative browser. <https://learn.microsoft.com/en-us/office/vba/api/word.options.ctrlclickhyperlinktoopen> Alt with a click opens the Research pane in Office. <https://learn.microsoft.com/en-us/answers/questions/4897352/changing-research-pane-access> The Windows key opens Start when it goes up, and many Linux desktops do the same with Super. Shift with a click opens a new window in browsers, which Viareto does not see anyway. In real apps the keys do this, tried on 24 December 2026. "Yes" means that the link opened and that the key was still seen as held. "Nothing" means that the app opened no link.

  | App | Fn | Shift | Control | Alt, Option | Windows key, Super, Command |
  | --- | --- | --- | --- | --- | --- |
  | macOS, TextEdit | yes | yes on macOS 26, nothing on 15 | nothing | nothing | nothing |
  | macOS, Preview | yes | nothing | nothing | nothing | nothing |
  | macOS, Terminal, with Command | yes | nothing | nothing | yes | yes |
  | macOS, Thunderbird, Slack | yes | not tried | not tried | not tried | not tried |
  | macOS, LibreOffice, with Command | yes | nothing | not tried | not tried | not tried |
  | Windows, SumatraPDF | | yes | yes | yes | yes |
  | Windows, Thunderbird | | yes | yes | yes | nothing |
  | Windows, Terminal, with Ctrl | | yes on Server 2025, nothing on 11 | yes | yes | nothing |
  | Windows, LibreOffice, with Ctrl | | nothing | yes | nothing | nothing |
  | X11, Okular | | yes | yes | nothing | yes |
  | X11, Konsole, with Ctrl | | yes | yes | yes | yes |
  | X11, Evince | | yes | nothing | nothing | yes |
  | X11, Thunderbird | | yes | yes | nothing | yes |

  The trial on macOS ran on 15.8.3 and 26.7.3, on Windows on 11 24H2 and Server 2025, and on X11 with Openbox on Debian 13. Openbox moves a window with Alt and a click, so no app there got the click. With Plasma 5 on X11, the link opened in the alternative browser with Shift from Okular, Evince, Thunderbird and Slack. Alt let Okular, Evince and Thunderbird open the link there, and with Super no app opened it.

## Mac picker background

The picker uses [NSGlassEffectView](https://developer.apple.com/documentation/appkit/nsglasseffectview) from macOS 26. The whole stack of controls is its content view so the buttons and labels stay above the glass. The standard style leaves the tint to the system. See also [the AppKit design session](https://developer.apple.com/videos/play/wwdc2025/310/). On older systems a rounded HUD uses [behind-window blending](https://developer.apple.com/documentation/appkit/nsvisualeffectview/blendingmode-swift.enum/behindwindow). A bitmap of the controls shows the layout and the corners. Only the compositor shows what is under the panel.

## Mac lists and menu tracking

- Moving one row of a view-based table can use the existing views. [AppKit's table update contract](https://developer.apple.com/documentation/appkit/nstableview/beginupdates()) covers selection and single moves. The AppKit test on macOS 27.3 checks the row object and the scroll offset before and after a drop.
- Apple [advises against changing items as a menu opens](https://developer.apple.com/documentation/appkit/nsmenudelegate/menuwillopen%28_%3A%29). Viareto keeps the current menu intact through tracking and applies the latest pending update after the close callback. [Canceling tracking](https://developer.apple.com/documentation/appkit/nsmenu/canceltrackingwithoutanimation()) dismisses it without a command.
- On December 30, 2026 a user on macOS 27.3 could select text in the terminal while the Viareto status menu remained open. Clicking the app that already has focus need not activate another app. During tracking, an [AppKit global event monitor](https://developer.apple.com/documentation/appkit/nsevent/addglobalmonitorforevents(matching:handler:)) observes mouse presses delivered to other apps. It cannot consume their clicks. A [local monitor](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/EventOverview/MonitoringEvents/MonitoringEvents.html) handles a second press delivered to the status button's own window. Each opening has its own listeners so a callback from a previous opening cannot close the next menu.

## Shortcuts for every app

- macOS: `RegisterEventHotKey` needs no permission, and the program hears of its own keys only. `CGEventTap` and a global event monitor would need one. The functions are not thread safe (`CarbonEvents.h` in the SDK).
- With `kEventHotKeyExclusive` the program is the only one that gets the press, and a second registration with this option fails with -9878. The header also promises an error when another program has the same keys without the option. That did not happen: the registration went through. Observed on macOS 27.3 on 23 December 2026.
- `CopySymbolicHotKeys` lists the shortcuts in the Keyboard settings of the system with their keys and whether they are on, but not what they do. The arrow and function keys have the flag of the Fn key there. A letter with this flag is a combination with the Globe key.
- While a menu is open, AppKit does not dispatch the presses. They wait in the queue of the Event Manager, and without help they arrive after the menu has closed. `ReceiveNextEvent` takes them from there in the meantime. Observed on macOS 15.8 and 26.7 in December 2026, with keys that a program pressed.
- A shortcut with F1 to F19 is registered without the Fn flag, although a press has it: the system adds the flag to both sides. It does not count F20 among these keys. A press of F19 without the flag did not arrive, nor one of F20 with it. `CGEventCreateKeyboardEvent` shows which keys have the flag. Observed on the same systems with F19 and F20.
- `PushSymbolicHotKeyMode`, which would keep the system's shortcuts away while a field records, works only for a program with access to Accessibility, says the header.
- macOS 15.0 refused shortcuts that have Option, Shift or both and no other modifier, for all programs in the App Sandbox. An engineer of Apple called that intended, against programs that read passwords. <https://developer.apple.com/forums/thread/763878> Reports disagree about whether 15.2 allows them again. Viareto refuses them in any case, because these keys type characters.
- Windows: `RegisterHotKey` fails when another program has the keys, with the same error for the keys of the system. The press arrives as a message, also while a menu of WinUI is open. The key is given as a virtual key code, which belongs to a layout and not to a place. Combinations with the Windows key are reserved for the system, and F12 for a debugger. <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey>
- X11: `XGrabKey` gives a combination to one program, and a second one gets `BadAccess`. Caps Lock and Num Lock count as held keys, so each combination is taken four times. The server repeats a key that stays down as a release and a press at almost the same time. While a menu of GTK is open it has the keyboard to itself, and a grabbed key arrives there.
- Wayland: the GlobalShortcuts portal asks the user, who can choose other keys. <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html> A program outside of a sandbox first names its desktop entry with `org.freedesktop.host.portal.Registry`. The portals of GNOME, KDE and Hyprland have the interface, the one for wlroots does not.
- GNOME 51.2, version 2 of the interface: `BindShortcuts` opens a dialog, and "Cancel" there gives the answer 2. GNOME remembers the answer, also one without keys, and answers the next `BindShortcuts` without a dialog. `ConfigureShortcuts` opens it again. Before a bind, `ListShortcuts` is empty. The keys come as `Press <Control><Alt>o`, with the first word in the user's language. A press brings an activation token. Observed on 24 December 2026.
- KDE has the keys of a program in every new session, and `ListShortcuts` gives them at once. Up to Plasma 6.3, each `BindShortcuts` opens the page for shortcuts in System Settings and returns before the user has chosen. From 6.4 there is a dialog, for commands that are new only, and also commands that the user has refused are known from then on. `ConfigureShortcuts` came with 6.5. <https://github.com/KDE/xdg-desktop-portal-kde/blob/v6.8.4/src/globalshortcuts.cpp> No version sends a token with a press; KWin 6.3.6 gave the new window the keyboard all the same. Observed with Plasma 6.3 on 24 December 2026. The later versions are from the source and were not tried.

## The clipboard

- macOS has no message about a change of the clipboard. A program compares `NSPasteboard.changeCount` from time to time, or calls `PasteboardSynchronize`, which needs no AppKit. <https://developer.apple.com/documentation/appkit/nspasteboard/changecount>
- Emptying the clipboard counts as the change, and writing the content after it does not. A program that reads at once can find nothing. A change by another reference took up to 1.4 ms to show. Both observed on macOS 27.3 on 23 December 2026.
- The functions of the Pasteboard Manager are not thread safe (`Pasteboard.h` in the SDK), so Viareto uses them under a lock.
- Apple has announced an alert for programs that read the general clipboard without an action of the user, with a choice for each app in System Settings. <https://developer.apple.com/documentation/updates/appkit> macOS 27.2 removed the switch that turns the alert on for a test. <https://developer.apple.com/documentation/macos-release-notes/macos-27_2-release-notes> A program outside the App Sandbox had `accessBehavior` "always allow" on macOS 27.3 on 23 December 2026. Whether the packaged application gets the alert was not tried.
- Password managers mark a secret with `org.nspasteboard.ConcealedType`, and a content that is there for a moment with `org.nspasteboard.TransientType`. <https://nspasteboard.org>
- song.link and album.link have a page for the same music in all services. The address is a letter for the service (`s` Spotify, `i` Apple Music, `t` Tidal, `d` Deezer, `y` YouTube) and the number that the service gives the song or album. Each form was opened once with a song, and all but YouTube's with an album, on 23 December 2026. The operator's own description could not be read.
- Windows lets one program at a time open the clipboard, and `GetClipboardSequenceNumber` tells about a change without opening it. A window on the list of `AddClipboardFormatListener` gets a message about each change. <https://learn.microsoft.com/en-us/windows/win32/dataxchg/using-the-clipboard#creating-a-clipboard-format-listener> So nothing can change between reading a content and replacing it. A program has to write with a window, because the clipboard has no owner otherwise. <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-openclipboard>, <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardsequencenumber>
- Password managers on Windows mark a secret with the format `ExcludeClipboardContentFromMonitorProcessing`, or with the number 0 in `CanIncludeInClipboardHistory`. <https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history-formats> Nothing documented marks a content that came from another device of the user.
- The head of the format "HTML Format" counts the bytes up to the parts of the HTML, so a link of another length moves these numbers. <https://learn.microsoft.com/en-us/windows/win32/dataxchg/html-clipboard-format>
- On Linux the program that copied something keeps it and hands it out for each paste, so it is gone when that program ends, unless a clipboard manager took it over. Under X11 any program can ask for it. <https://x.org/releases/current/doc/xorg-docs/icccm/icccm.html>
- A Wayland program gets the clipboard only while one of its windows has the keyboard. The protocols `ext-data-control-v1` and `wlr-data-control-unstable-v1` are for programs without a window, and a compositor need not have them. <https://wayland.app/protocols/ext-data-control-v1> Viareto uses them, and XWayland where they are missing. It was tried under sway 1.10 and under Xvfb on 23 December 2026. GNOME Shell 48.7 does not have them. There a text of Viareto reached Wayland programs through XWayland, and one of `wl-copy` came back, on the same day. Without XWayland a copy fails there, and Viareto says so. GNOME Shell 51.2 did not have them either on 24 December 2026.
- Both protocols tell about each new content, and first about the one that is there. X11 does that with the XFixes extension. <https://gitlab.freedesktop.org/xorg/proto/xorgproto/-/blob/master/fixesproto.txt> XWayland under GNOME Shell 51.2 told a program without a window about what Wayland programs copied, on 24 December 2026.
- The time in a request for the X11 clipboard decides between two programs: the server refuses one that is older than the last change. The Wayland protocols have nothing like it, and the last program wins.
- KeePassXC and `wl-copy --sensitive` mark a secret on Linux with the type `x-kde-passwordManagerHint`, which comes from the clipboard manager of KDE. There is no standard for it. <https://github.com/keepassxreboot/keepassxc/blob/develop/src/gui/Clipboard.cpp>
- `xclip` hands out what it has under any name that is asked for, a picture too. A program has to read the list of formats first.

## Links into desktop apps

Some services document how a web link maps to a link of their app, and many do not. The catalog, `crates/core/src/services/table.rs`, names the source of every form. This is where they come from, as of 22 December 2026:

| Source | Services |
| --- | --- |
| Documentation of the service | Microsoft Teams (`/l/` links), Slack, Telegram, Linear, Todoist, Spotify, Microsoft Store, Evernote |
| The service's own page, which hands the link to its app | Zoom, Microsoft Teams (`/meet/` links and the hosts for private use and for the US government), WhatsApp, Signal, FaceTime, Apple Music, Apple Podcasts, Apple TV, App Store, TIDAL, Deezer |
| Documentation of the tool that the app is built with | ClickUp |
| A program under a permissive license, see [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) | Discord, Figma, Notion, Asana, Steam, WorkFlowy |

Real apps got links from Viareto on 23 and 24 December 2026, on the machines of GitHub Actions and without an account. "Yes" means that the app started with the link or was running and came to the front with it.

| App | Link | macOS 15 and 26 | Windows Server 2025 | Windows 11 ARM64 | Ubuntu 24.04 |
| --- | --- | --- | --- | --- | --- |
| Zoom 7.2 and 7.3 | A meeting with a passcode | Yes | Yes | Yes | Yes. It looked for the meeting and named its number |
| Slack 4.53 | A channel | Yes | Not installed | Yes | Yes, from the package for Debian |
| Discord | An invitation | Yes | Yes. The window has the address of the invitation | Yes, the same | Yes. It said that the invitation is not valid |
| Telegram | A channel | Yes | Not installed | Not installed | Yes |
| Microsoft Teams | A chat | Not tried | Yes | Yes | No app |
| Microsoft Store | A page of an app | No app | No app | Yes | No app |
| Podcasts, Music | A show, an album | Yes | No app | No app | No app |

Without an account Slack, Telegram and Teams show their first page, so this does not prove that they go to the right channel or chat. The conversions of the other services have not been tried in their apps.

Zoom's staff call the scheme `zoommtg` deprecated, and its launch page still uses it. <https://devforum.zoom.us/t/deprecated-client-url-scheme/55701>

The scheme finds the app: Launch Services on macOS, `AssocQueryString` on Windows and `x-scheme-handler/…` in the desktop entries on Linux know who takes it. An identity per platform and per edition of an app is not necessary, and an app that does not declare the scheme could not open the link anyway. Windows names only the app that it would start. The others that take the scheme are not listed there.

Windows changes a link without a path on its way to the app: `scheme://join?id=1` arrives as `scheme://join/?id=1`. The CI showed it on Windows Server 2025 and Windows 11. Telegram Desktop accepts both. The links to Slack and Todoist have the same shape. Slack starts with such a link; whether it goes to the channel, and what Todoist does, is not verified. <https://github.com/telegramdesktop/tdesktop/blob/be80088b699f1e9e3f1a1c1f9cc7302d97978441/Telegram/SourceFiles/core/local_url_handlers.cpp>

Looked at and left out:

- No link for the app is known: Google Meet, Webex, YouTube, X, Reddit, Bluesky, Airtable, monday.com, Craft, Framer, Pitch, Loom, 1Password, Jira, Confluence, GitHub Desktop, Zoho, Obsidian. The first six are in the catalog without an app, so the user can choose one.
- Slack links of an organization (`acme.enterprise.slack.com`) and of `slack-gov.com`: the app keeps an organization with another identity, and no account of either kind was at hand.
- Miro and Trello: only users report a form of the link, `miroapp:` for Miro, and no page or program confirms it. <https://community.miro.com/ask-the-community-45/opening-a-board-url-in-the-desktop-app-by-passing-it-as-a-parameter-14254>
- Messenger and Skype: the desktop apps are gone.
- Apple Maps: its page has only the scheme without a form for a place.
- `steam://openurl/…`, which can open the link in the default browser again.

### The workspaces of Slack

The app writes the workspaces that it is signed in to into `storage/root-state.json` in its data folder. The object `workspaces` has an entry for each, with `id`, `domain` and `name` among others. The folder also has the session of the user, and Viareto opens no other file there.

On December 29, 2026, both entries in the [public example](https://github.com/Browsers-software/browsers/blob/b9264c7f9fbd293a71b2d760d3e7d6dbff7f56b8/src/slack_profiles_parser.rs#L144) had the workspace ID as the key and the same value inside the entry. Viareto requires the two to match before using the domain. Synthetic state files tested on Linux are evidence for Viareto's behavior only. A future Slack release may change this private file format.

| Edition | Data folder |
| --- | --- |
| macOS, from slack.com | `~/Library/Application Support/Slack` |
| macOS, from the App Store | `~/Library/Containers/com.tinyspeck.slackmacgap/Data/Library/Application Support/Slack` |
| Windows, the installer for one user | `%APPDATA%\Slack` |
| Windows, the [deployment MSIX](https://slack.com/help/articles/212475728-Deploy-Slack-for-Windows) | `%LOCALAPPDATA%\Packages\com.tinyspeck.slackdesktop_8yrtsj140pw4g\LocalCache\Roaming\Slack` |
| Windows, from the Microsoft Store | `%LOCALAPPDATA%\Packages\91750D7E.Slack_8she8kybcnzg4\LocalCache\Roaming\Slack` |
| Linux, the package for Debian or Fedora | `~/.config/Slack` |
| Linux, from Snap | `~/snap/slack/current/.config/Slack` |
| Linux, from Flathub | `~/.var/app/com.slack.Slack/config/Slack` |

On December 26, 2026, Slack 4.53 made the folders in this table except for the Mac App Store and the deployment MSIX. The tests used macOS 26, Windows Server 2025, Windows 11 and Ubuntu 24.04 without an account. Slack names the file in its own code and writes it after sign-in. [Slack's instructions](https://slack.com/help/articles/360048367814-Update-the-Slack-desktop-app) also identify the Mac App Store container and the Microsoft Store package. macOS may ask permission to open another app's container. Viareto tries the Mac App Store folder only with Full Disk Access. The sandboxed development build does not read either folder.

Windows 10 and later can report the [app ID of the handler](https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/ne-shlwapi-assocstr) for `slack:`. A packaged app's ID starts with [the package family](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/package-identity-overview) and an exclamation point. Viareto uses only the corresponding folder above, without enumerating packages. Slack documents [a migration exception](https://slack.com/help/articles/212475728-Deploy-Slack-for-Windows) for the deployment MSIX. If its file is missing, Windows may still keep the data under `%APPDATA%`. A signed-out, damaged or inaccessible list never triggers that fallback. On December 29, 2026, a disposable Windows Server Core 2022 container (10.0.20348) used a test handler, three synthetic app IDs and separate lists for the classic installer, Store, deployment MSIX and an unrelated package. Windows returned the configured IDs. All 24 offline routes used the expected link, including the cases with missing, locked and malformed files. The trial did not install those Slack editions or sign in.

`message` and `thread_ts` in a link of Slack are not documented. Browsers uses them, and so do [other](https://github.com/vacuumlabs/report-bot/blob/master/client/src/routes.js) [programs](https://github.com/langchain-ai/open-swe/blob/main/openswe/threads/summary.py). The desktop program passes every parameter on to its page. It uses `slack://doc?team=…&id=…` for its own canvases. Nobody has yet tried these three with an account.

Mastodon has a server for every community, and a server can have any name. NodeInfo would tell, but asking for it is a request over the network, and Viareto sends none for this. No list of servers with a permissive license was found. So the catalog knows the two servers of the project itself, and on every host the address of a post: `/@name/` and a number of at least 15 digits. A profile on another server is not recognized. <https://docs.joinmastodon.org/entities/Status/>

## Data for link cleanup

| Data | License | Use in Viareto |
| --- | --- | --- |
| Firefox query stripping list | Served without a stated license; Firefox is MPL-2.0 | A check of Viareto's own list |
| ClearURLs rules | LGPL-3.0 | Not compiled in. At most a file the user adds |
| AdGuard URL tracking filter, Neat URL | GPL | Not bundled |
| Brave query filter | MPL-2.0 | Reference only |

Viareto ships its own list under MIT, built from public documentation of each parameter. The `url` crate (MIT or Apache-2.0) parses links by the same standard that browsers use.

## The tray on Linux

`StatusNotifierItem` puts an icon into the panel, and `com.canonical.dbusmenu` describes its menu. The panel draws both. Plasma has it built in; GNOME needs an extension, which Ubuntu brings. A panel can start later than the program or start again, so the program watches the bus name `org.kde.StatusNotifierWatcher`. <https://specifications.freedesktop.org/status-notifier-item-spec/latest/>, <https://github.com/ubuntu/gnome-shell-extension-appindicator>

An entry has a label, an icon by name or as a PNG, a check mark and a shortcut. There is no title for a group, no word about the held keys, and no way for the program to open the menu, so Viareto opens one of its own for a shortcut. The panel can pass an activation token before it reports a click, with the method `ProvideXdgActivationToken`. xfce4-panel prints a shortcut next to the entry, and a press of these keys does nothing; observed on 23 December 2026. Other panels were not tried with shortcuts.

Plasma looks for the icon of an item in its own theme first, and then in the folder of `IconThemePath`. For a name that the theme does not have, it cuts the name at the last hyphen and tries again, and keeps `-symbolic` at the end. `com.stokaro.viareto-filled-symbolic` became `com.stokaro.viareto-symbolic` in this way, which the package installs. So the names of the signs have no other hyphen. Observed with Plasma 6.6.7 and KIconThemes 6.24 on 25 December 2026. <https://invent.kde.org/plasma/plasma-workspace/-/blob/master/applets/systemtray/statusnotifieritemsource.cpp>, <https://invent.kde.org/frameworks/kiconthemes/-/blob/master/src/kiconloader.cpp>

## The notification area on Windows

`Shell_NotifyIcon` puts an icon beside the clock and sends the clicks on it to a window of the program. With version 4 of its messages, a click, a right click and the keys each come as a message of their own, with the place of the icon. When the task bar starts again it sends the message `TaskbarCreated` to every window of the top level, and the program has to add its icon again. A window that only gets messages does not hear this, nor that the colors change or that the session ends. <https://learn.microsoft.com/en-us/windows/win32/shell/notification-area>, <https://learn.microsoft.com/en-us/windows/win32/shell/taskbar>

The color of the task bar is a choice of its own, apart from the one for apps. There is no documented function for it. Programs read `SystemUsesLightTheme` below `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`.

When the session ends, every window gets `WM_QUERYENDSESSION` and then `WM_ENDSESSION`. The program can be stopped as soon as it has answered the second one, and it has five seconds for that. <https://learn.microsoft.com/en-us/windows/win32/shutdown/wm-endsession>

## Notices

### macOS

- An application needs the permission of the user for notices. The system asks once, in a notice of its own with "Allow" and "Don't Allow", and the application learns the answer later. <https://developer.apple.com/documentation/usernotifications/asking-permission-to-use-notifications>
- The signature of a developer is not needed: an application with an ad-hoc signature is asked about, and its notices come with its icon and with buttons that work. Observed on macOS 15.8.3 and 26.7.3 on 25 December 2026.
- Of two notices at once the user sees the last one. The first one was there for two seconds in one try of four, and otherwise it was only in the list. A notice with the identifier of one that is on the screen takes its place after about a second. Observed on macOS 15.8.3 and 26.7.3 on 25 December 2026.
- `UNUserNotificationCenter` ends a program that is not in a bundle, so Viareto does not touch it then.
- The Notification Center is turned off on the machines of GitHub Actions. `launchctl enable` and `launchctl bootstrap` with `com.apple.notificationcenterui.agent` start it.

### Windows

- A program without a package shows notices under a name (`AppUserModelID`) that it gives to `CreateToastNotifierWithId`. The name needs a key below `Software\Classes\AppUserModelId` with `DisplayName`, and `IconUri` for the icon. `IconUri` takes the path of an `.ico` or a `.png`. With the path of a program, also with `,0` after it, the place of the icon stays empty. The page that described this key is gone from the documentation of Microsoft. Observed on Windows 11 (arm64) on 25 December 2026.
- `ToastNotifier.Setting` fails with `0x80070490` until the first notice was shown. Later it says whether the user or an administrator has turned the notices off. <https://learn.microsoft.com/en-us/uwp/api/windows.ui.notifications.toastnotifier.setting>
- While "Do not disturb" is on, `Setting` still says `Enabled`, no notice appears, and it waits in the notification center. On Windows Server 2025 it was on again after it had been turned off in Settings.
- `Activated` reaches the program that showed the notice while it runs, with the `arguments` of the button. A press on the notice itself has the text of `launch`.
- A notice with the tag and the group of an older one replaces it. While the older one is on the screen, it goes away and the new one comes about 4 seconds later or, in some tries, not at all. After `ToastNotificationHistory.Remove` for the older one the new one came within half a second. Two notices at once come one after the other on Windows 11. On Windows Server 2025 the second one came after 20 seconds, or not within 25. Observed on 25 December 2026.
- The press goes to `ShellExperienceHost`. On Windows Server 2025 `SetForegroundWindow` then failed each time in the program that showed the notice, and on Windows 11 (arm64) it worked. An `INotificationActivationCallback` in place of the event changed nothing, and neither did `SPI_SETFOREGROUNDLOCKTIMEOUT`. After an empty event of the mouse from `SendInput` it worked each time. Observed on 25 December 2026. PowerToys sends such an event too. <https://github.com/microsoft/PowerToys/blob/main/src/modules/fancyzones/FancyZonesLib/WindowUtils.cpp>

### Linux

- `org.freedesktop.Notifications` shows notices and reports the buttons with `ActionInvoked`. The service gives a token for the window to open just before, with `ActivationToken`. Without `actions` in its capabilities it has no buttons, and with `body-markup` the text needs its characters escaped. <https://specifications.freedesktop.org/notification/latest/>
- GNOME shows the buttons when the pointer is on the notice. GNOME and Plasma forward the token, and the settings of Viareto then opened with the keyboard. Observed with GNOME 51.2 and Plasma 6.6.7 on 25 December 2026.
- A notice can name an older one in `replaces_id`. When the older one has left the screen and is only in the list, Plasma puts the new one into the list too and does not show it. GNOME shows it. Observed with Plasma 6.6.7 and GNOME 51.2 on 25 December 2026. Viareto closes the older one and sends a new one.

## Installing on Windows

Observed on 24 December 2026 on Windows Server 2025 (x64) and Windows 11 (arm64, build 26200), with an MSI for the current user. What has a link comes from there.

- On Windows 11 a user without the rights of an administrator can install such an MSI. On Windows Server the same user gets the error 1625: the log says that the policy `DisableMsi` is 1 there.
- Windows lists the MSI of one user under `HKEY_LOCAL_MACHINE`, not under the user's own key. Its icon is in `%APPDATA%\Microsoft\Installer`.
- "Uninstall" runs `msiexec /X{code}`. Windows Installer then asks once and shows a progress bar (`UILevel` 3), and a program that it starts can show a window. The progress bar is above that window, unless the window is a topmost one.
- With windows, Windows Installer asks the user to close a program whose files it replaces. Without them it ends the program through the Restart Manager and starts it again, if the program called `RegisterApplicationRestart`. Windows does that only for a program that ran for a minute. <https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-registerapplicationrestart>
- On arm64 a custom action of the sequence with windows cannot start a program without waiting for it (error 1631). The sequence of the service can.
- An update keeps the user's choice of the default browser, because the names of the classes stay the same.
- When the default browser is removed, the choice still names it. The next link opens the question which browser to use, with the ones that are left. No link is lost.
- The files of WinUI from the Windows App SDK 2.7.2 import only the C runtime that is part of Windows 10 (`ucrtbase` and `api-ms-win-crt-*`), none of the Visual C++ libraries.

## Picker placement under X11

Any client can read the pointer's position and ask for a place of its window. The window manager puts a new window where it wants, so the request has to come after the window is on the screen. `_NET_WM_STATE_ABOVE` keeps the window above the others. GTK 4 has no functions for this: `gtk_window_move()` and `gtk_window_set_keep_above()` are gone. <https://docs.gtk.org/gtk4/migrating-3to4.html>, <https://specifications.freedesktop.org/wm-spec/latest/>

The picker of the Linux shell does this over a connection of its own. Under Openbox on a virtual screen the window is at the pointer at most 25 ms after the shell gets it, drawn by the processor.

## Picker placement on Wayland

A Wayland client cannot place a normal window or read the pointer's position. It cannot take the keyboard by itself either: it needs an activation token, and it passes one on to the browser it starts so that the browser comes forward. <https://wayland.app/protocols/xdg-activation-v1> Global shortcuts go through a portal.

Observed on 23 and 24 December 2026, each compositor without a monitor. A GTK 4 window filled the screen, and a real click in it opened a link in Viareto. Firefox or Chromium ran behind it.

| | GNOME Shell 51.2, 48.7 | KWin 6.8.4, 6.3.6 | Sway 1.12 | niri 26.04 | labwc 0.20.2 | COSMIC 1.12 | Hyprland 0.57.2 | X11, Openbox |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Place of a new window | middle | middle | middle | middle | middle | top, middle | middle | at the pointer |
| Above a fullscreen window, with a token | yes | yes | no | yes | yes | yes | yes | yes |
| The same without a token | yes | yes | no | no | yes | yes | yes | yes |
| The keyboard at once | yes | yes | only when it is visible | only when it is visible | yes | yes | yes | yes |
| A running browser comes forward with a token | yes | yes | see below | yes | yes | yes | see below | yes |
| The same without a token | no | no | no | no | no | yes | no | yes |
| Layer-shell | no | yes | yes | yes | yes | yes | yes | |

- With 6.8.4 the order of the windows comes from a script in KWin, because there were no pictures. A click with a token was tried with 6.3.6 only.
- Sway keeps every new window behind one that fills the screen, whatever token it has. A window that asks for the whole screen itself comes to the front, and the other one is not on the whole screen any more. A running browser gets the keyboard on Sway only with `focus_on_window_activation smart` or `focus`. By default Sway marks it as urgent. Behind a fullscreen window it stays hidden in any case.
- Hyprland ran on a virtual graphics card, with the settings it has without a configuration. It brings a running browser forward only with `misc:focus_on_activate`, which is off by default. That setting was not tried. <https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/config/values/ConfigValues.cpp>
- A layer-shell surface was above the fullscreen window and had the keyboard without a token on KWin, Sway, niri, labwc, COSMIC and Hyprland. A surface that covers the output learns the pointer's position from the `enter` event. It came at once on KWin, niri, labwc and Hyprland. On Sway and COSMIC it came only when the pointer moved. <https://wayland.app/protocols/wlr-layer-shell-unstable-v1>
- A window learns the held modifiers when it gets the keyboard, a normal one as well as a layer-shell surface. That was so on GNOME, KWin, Sway, niri, labwc, COSMIC and Hyprland. Before that no compositor tells them.
- Mutter gives a useful token only to a window that has the keyboard, and takes the token only while that window still has it. A picker that closes at once leaves a running browser behind the other windows with the note that it demands attention. Viareto keeps the window, invisible, until the browser has the keyboard.
- A window that is open and not active comes to the front with a token, or when the program closes and opens it again.
- GTK 4 shows the mark of the focus only for three seconds after a key, so the picker switches it on again.

### The token of a click

GLib and KIO make a token only for a program whose desktop entry says `StartupNotify=true`, on the command line as well as over the session bus. <https://specifications.freedesktop.org/desktop-entry/latest/recognized-keys.html> Observed on 24 December 2026 with Plasma 6.3 and GNOME 48:

| The link comes from | Token |
| --- | --- |
| Evince, Thunderbird, a GTK 4 app through the portal | in the platform data of the call over the bus |
| The same without the bus | `XDG_ACTIVATION_TOKEN` |
| Okular, Konsole (a click) | `XDG_ACTIVATION_TOKEN`; KIO does not use the bus |
| LibreOffice, `xdg-open` in a terminal | none |

A program in a Flatpak opens links through the same portal, which passes the token of the app on. <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.OpenURI.html> A program in a snap that calls `xdg-open` reaches `snapd`, which starts `xdg-open` outside, so the link has no token. <https://github.com/canonical/snapd/blob/master/usersession/userd/launcher.go> Neither was tried with a real package here.

The token comes in `XDG_ACTIVATION_TOKEN`. A program that is linked with GTK 4 does not find it there: the library takes the variable out of the environment while it loads, before `main`. `/proc/self/environ` still has it. <https://gitlab.gnome.org/GNOME/gtk/-/blob/gtk-4-18/gdk/gdk.c>

GNOME had no program left that it waited for after the link had opened, so the pointer does not go on showing that something starts.

### What Viareto does

- Where the compositor has layer-shell, the picker is [a surface of it](../decisions/layer-shell.md). It opens at the pointer and above a window that fills the screen, with or without a token, and takes the keyboard only when it should.
- On GNOME the picker is a normal window, and the compositor chooses its place. Its request carries the token of the click. No extension for GNOME Shell: the behavior there is good enough without one.
- The key for the alternative browser does nothing on Wayland. Only the surface with the keyboard learns the held keys. A surface that takes the keyboard for a moment would learn them, but the user's window would lose the focus for that moment with each link, also when no question follows.

### The picker as a surface of layer-shell

Tried on 25 December 2026 with Viareto itself. The window with the link filled the screen, and a browser ran behind it.

| | KWin 6.3.6, 6.6.7 | Sway 1.10, 1.12 | niri 26.04 | labwc 0.20.2 | COSMIC 1.12 | Hyprland 0.57.2 |
| --- | --- | --- | --- | --- | --- | --- |
| Place | at the pointer | middle | at the pointer | at the pointer | middle | at the pointer |
| Above the fullscreen window, which stays so | yes | yes | yes | yes | yes | yes |
| Has the keyboard after a click | yes | yes | yes | yes | yes | yes |
| Leaves the keyboard for a link that nobody clicked | yes | yes | yes | yes | yes | yes |
| Gets it with a click on the picker | yes | yes | yes | yes | yes | yes |
| The browser comes to the front | yes | behind the fullscreen window | yes | yes | yes | a new window yes, one that ran before no |

- Sway, niri, labwc and Hyprland take the keyboard from a surface at the moment when its mode changes from `exclusive` to `on-demand`, and give it to a window. KWin and COSMIC leave it there.
- KWin gives the keyboard to a surface on the screen only when its mode changes from `none` to another one. From `on-demand` to `exclusive` nothing happens.
- With 6.3.6, KWin in a window of Sway and without a graphics card, a surface above a fullscreen window was sometimes drawn only after the pointer had moved. The same happened with a surface of another program.
- KWin 6.8 could not be tried: without a graphics card it ends as soon as somebody asks for a picture of the screen, also without Viareto.
- GTK shows no window that has no color at all, so the surface that looks for the pointer has a color with an opacity of 0.5 percent. Without that, the pointer never enters it.
- gtk4-layer-shell tells GTK that every surface is the active window. The keyboard has to be read from the events of the focus.
- With two outputs, one with a scale of 2, the picker was on the one with the pointer. When its output was switched off, it moved to the other. With no output at all it waited, and came back with the first one.

### LayerShellQt on Plasma 6

Observed on December 28, 2026 on Ubuntu 26.04 arm64, Qt 6.10.2, LayerShellQt 6.6.4 and a nested KWin 6.6.7. A [virtual pointer](https://wayland.app/protocols/wlr-virtual-pointer-unstable-v1) on the outer Sway gave KWin a real pointer seat. Its coordinates on the 1400 × 1000 output were (570, 430).

- The `viareto-pointer` layer received the position on entry. KWin put the picker at (426, 367) and reported (144, 63) inside it, the center of the marked entry. The keyboard mode changed from exclusive to on-demand. A quiet picker opened at (381, 442) with keyboard mode none.
- With only a keyboard in the seat, there was no pointer entry. The question then opened in the middle. A separate Sway 1.11 test of the application confirmed a new layer and configuration acknowledgment after disabling its sole output and enabling it again.
- [LayerShellQt 6.3.4](https://invent.kde.org/plasma/layer-shell-qt/-/blob/v6.3.4/src/interfaces/window.h) exposes the anchors, margins, scope and keyboard mode on a window. The [Debian 13 module](https://packages.debian.org/trixie/qml6-module-org-kde-layershell) has that version. This comparison checked its declarations only.

## Other link routers

| Project | Platform | License | Stack | Worth knowing |
| --- | --- | --- | --- | --- |
| [Finicky](https://github.com/johnste/finicky) | macOS | MIT | Go, TypeScript, Objective-C | Rewrite, then match; configuration is a script file |
| [Browserosaurus](https://github.com/will-stone/browserosaurus) | macOS | GPL-3.0 | Electron | Archived in 2025. Picker only |
| Choosy, OpenIn, Bumpr | macOS | Closed | | Rules, prompts, scripts; OpenIn also routes mail and files |
| [BrowserPicker](https://github.com/mortenn/BrowserPicker) | Windows | MIT | C# | Rules by host, prefix, regex and source app; checks links locally before any network request |
| [Browser Torero](https://github.com/coezbek/browsertorero) | Windows | Apache-2.0 | C++, Win32 | Resident process, so a click only hands over the link |
| [Hurl](https://github.com/U-C-S/Hurl) | Windows | MIT | C# WinUI with a Rust launcher | A small launcher in front of a heavier interface process |
| [BrowseRouter](https://github.com/nref/BrowseRouter) | Windows | MIT | C# | No interface; a notification says which browser was chosen |
| [Junction](https://github.com/sonnyp/Junction) | Linux | GPL-3.0 | GJS, GTK 4, libadwaita | Picker only; leaves placement to the compositor |
| [wye](https://github.com/psoldunov/wye) | Linux | MIT | Rust, GTK and Qt front ends | A D-Bus service with a front end per desktop; data files for services and tracking parameters |
| [Browsers](https://github.com/Browsers-software/browsers) | All three | MIT or Apache-2.0 | Rust, Slint | The closest existing project. One crate for core and interface; drawn controls |
| [LinkUnbound](https://github.com/rgdevment/LinkUnbound) | All three | GPL-3.0 | Rust, Slint and Tauri | Core and platform crates split; source app from the systemd scope |
| [Linkquisition](https://github.com/Strobotti/linkquisition) | All three | MIT | Go, Fyne | Plugins that do not work on every system |

No existing router has native controls on all three systems together with Velja's range of functions. That is the place Viareto takes.

### Window requests on Plasma

Observed on December 28, 2026 on Ubuntu 26.04 arm64, Qt 6.10.2, KDE Frameworks 6.24 and a nested KWin 6.6.7.

- [KWindowSystem](https://api.kde.org/kwindowsystem.html) accepts a token before a call to `activateWindow`. Its [Wayland backend in 6.13](https://invent.kde.org/frameworks/kwindowsystem/-/blob/v6.13.0/src/platforms/wayland/windowsystem.cpp) keeps the last token. The shell clears it after use. In the native test the Wayland trace showed the example token in exactly one activation request. The compositor decides which requests to grant.
- [Qt Quick announcements](https://doc.qt.io/qt-6.8/qml-qtquick-accessible.html#announce-method) need Qt 6.8 or later. An [AT-SPI listener](https://gnome.pages.gitlab.gnome.org/at-spi2-core/libatspi/method.EventListener.register.html) received one `object:announcement` with the test message. The test did not check speech.

## Plasma on X11

On 28 December 2026 the Qt 6.10.2 build ran on a separate Xvfb display with Openbox, with the panel in a private Plasma 6.6.7 session on Ubuntu 26.04 arm64.

- Qt uses the same logical coordinates for [the cursor](https://doc.qt.io/qt-6.8/qcursor.html#pos), [the available screen](https://doc.qt.io/qt-6.8/qscreen.html#availableGeometry-prop) and the position of a frameless window. The marked choice appeared at the cursor. A quiet window left that point outside its bounds and did not take the keyboard. Both placements also worked at 150% with [Qt scaling](https://doc.qt.io/qt-6.8/highdpi.html#qt-scale-factor). A request for an 800 × 540 window there gave 799 × 540 on opening. Viareto ignores one logical pixel of rounding per dimension on a fractional X11 display. A larger resize is still reported.
- The menu opened by a shortcut initially appeared where Openbox placed its window. At (92, 83) and (1350, 950) on a 1400 × 1000 display, the Qt shell now places the menu at the pointer. The window leaves room for a submenu. Without a compositor that room appeared black. The [Qt window mask](https://doc.qt.io/qt-6.8/qwindow.html#setMask) is a hint on some systems. The [XCB backend](https://github.com/qt/qtbase/blob/v6.10.2/src/plugins/platforms/xcb/qxcbwindow.cpp#L2616-L2629) sets the bounding shape on X servers with the Shape extension. Restricting that shape to the menus left the desktop visible. At both 100% and 150% a pointer could cross into the submenu at the bottom right and select its first command.
- A panel command arrived over D-Bus while Shift was down. [Querying the keyboard modifiers](https://doc.qt.io/qt-6.8/qguiapplication.html#queryKeyboardModifiers) gave Shift even though no Viareto window had the keyboard. This query is limited to X11.
- [Qt Quick Menu](https://github.com/qt/qtdeclarative/blob/v6.10.2/src/quicktemplates/qquickmenu.cpp#L2240-L2245) can close on Alt to return to a menu bar. The tray window has no menu bar. Without handling Alt in that window, Ctrl+Alt+W closed the menu on Alt and opened it again on W.
- The [KDE recorder](https://github.com/KDE/kguiaddons/blob/v6.24.0/src/recorder/kkeysequencerecorder.cpp#L415-L468) can finish on a key press. On this X server, holding a key also produced a release after 662 ms with no repeat flag. The [Qt XCB backend](https://github.com/qt/qtbase/blob/v6.10.2/src/plugins/platforms/xcb/qxcbkeyboard.cpp#L877-L891) looks for the next press in the queue. The recorder allows a frame for that press before restoring the shortcuts.

## Desktop selection on Linux

The [Desktop Entry Specification](https://specifications.freedesktop.org/desktop-entry/latest/recognized-keys.html) defines `XDG_CURRENT_DESKTOP` as a colon-separated list. Viareto checks each entry for a desktop name. The choice of GTK or Plasma and the override are [Viareto conventions](../development.md#trying-the-plasma-windows).

On Unix, [`CommandExt::exec`](https://doc.rust-lang.org/stable/std/os/unix/process/trait.CommandExt.html#tymethod.exec) returns only on failure. The [launcher test](../../apps/viareto-launcher/tests/selection.rs) compares the starting PID with the one that receives the arguments. It checks the activation token and each byte of the arguments, including a non-UTF-8 argument, and a nonzero exit from the selected program.

On December 28, 2026 on Ubuntu 26.04 arm64 in a nested Plasma 6.6.7 Wayland session, both binaries ran from the same directory with spaces and Cyrillic letters in its name. The executable of the process that took the bus name matched the desktop list and each explicit override. A GNOME value was supplied in the process environment on this Plasma session. The two test browsers received twelve distinct links once each, including simultaneous requests, bus activation and a failed display check.

## Using the installed Plasma application

On December 28, 2026, the common package and both shell packages from an arm64 staging build ran in an isolated Ubuntu 26.04 session. This was Plasma 6.6.7 with Qt 6.10.2, Breeze, KWin on Wayland nested in Sway, a 1400 × 1000 display at scale 1, two test browsers and a new home directory. The public command ran `viareto-plasma`. All default browser changes stayed in that home.

- In [Welcome](../../screenshots/plasma/linux-kde-qt-welcome-light.png), Make Default changed the status. With Ask Every Time selected, `gio open https://click.example/link-one` put up the [picker](../../screenshots/plasma/linux-kde-qt-picker-light.png). Choosing the second browser opened the link there. A link to `second.example` went there by rule without a question.
- [Settings](../../screenshots/plasma/linux-kde-qt-rules-light.png) showed both the working rule and a warning for a missing browser. The open window followed the switch to Breeze Dark. Opened the [rule editor](../../screenshots/plasma/linux-kde-qt-editor-dark.png) and canceled.
- A secondary click on the tray icon opened the [panel's own menu](../../screenshots/plasma/linux-kde-qt-panel-dark.png). In [History](../../screenshots/plasma/linux-kde-qt-history-dark.png), Open In reopened the first link in the first browser. The [log](../../screenshots/plasma/linux-kde-qt-log-dark.png) showed another link received, matched and opened by the second browser.
- With a question open, a second link joined it. In [Choose for Each](../../screenshots/plasma/linux-kde-qt-waiting-dark.png) the first link went to the first browser and the second to the second. The browsers recorded six openings for five incoming links and one deliberate reopen. Quit from the panel ended the process.

These are observations of the installed desktop on a virtual display. They do not measure graphics performance or behavior on a physical multi-monitor setup.

## Replacing a portable installation on Linux

On December 29, 2026 on Debian 13 for x86_64 and AArch64, [GNU coreutils 9.7](https://www.gnu.org/software/coreutils/manual/html_node/mv-invocation.html) exchanged two nonempty directories on the same tmpfs with `mv -T --exchange --no-copy`. An exchange between that mount and `/dev/shm` failed with `Invalid cross-device link`. The [test](../../research/portable-updates/exchange.sh) ran the installed CLI after failure, upgrade and rollback and checked the default browser registration and settings in a temporary home. The [results](../decisions/updates.md) cover the GTK and Plasma archives. The [Linux rename operation](https://man7.org/linux/man-pages/man2/rename.2.html) requires support from the filesystem.

## Checking a purchase in a running application

On December 29, 2026, [the local test](../../research/store-access/README.md) used [SKTestSession](https://developer.apple.com/documentation/storekittest/sktestsession) on macOS 27.3 arm64 with Xcode 27.2. A verified non-consumable was present in [currentEntitlements](https://developer.apple.com/documentation/storekit/transaction/currententitlements) both before and after finishing the purchase. With an immediate purchase at launch, starting a [transaction listener](https://developer.apple.com/documentation/storekit/transaction/updates) did not guarantee observing the initial grant. A simulated refund removed the entitlement. The [store proposal](../decisions/store-purchases.md) covers the separate roles of the current list and updates. Only the local Xcode environment was tested.

A separate zero-price trial kept its [original purchase date](https://developer.apple.com/documentation/storekit/transaction/originalpurchasedate) after the [trial transaction](../../research/store-access/apple/Trial.swift) finished, while the paid product was active and after a refund of the paid product. The simulated purchase preceded the test by one day. The test read the original date from the verified transaction each time. In eight of ten launches the trial was still absent on the first read after finishing. A second or third read found it. The test made only one request for the product.

On December 31, 2026, [tests of the adapter](../../xtask/src/check-store/StoreTests.swift) on macOS 15.8.3 with Xcode 16.4 and on 26.7.3 with Xcode 26.6 added these facts about the local store:

- macOS decides at the start of a program which store its purchases go to. The program that creates the first `SKTestSession` for its identifier still sends `Product.purchase()` to the sandbox of the App Store, where a window asks for an account. From its next start on it stays local. The program needs the entitlement `com.apple.security.get-task-allow`.
- `Product.purchase()` fails with "Unable to Complete Request" when the program has no window. On macOS 15.2 and later `purchase(confirmIn:)` takes one.
- `Transaction.latest(for:)` has a refunded purchase with its `revocationDate`, also when the refund came while the program did not run. `currentEntitlements` leaves it out.
- With `askToBuyEnabled` a purchase through `Product.purchase()` answers `pending`, and the transaction comes through `Transaction.updates` after the approval.
- The local store gets slow on a busy Mac and loses nothing. On January 1, 2027, three hosted runners with macOS 15 and a load above 65 answered a purchase after 5 to 55 seconds. The word about a refund came through `Transaction.updates` 19 times out of 19, after 2 to 19 seconds. Without other load it came 70 times out of 70, after about 0.6 seconds.

### Identifying a Windows add-on and its acquisition date

Microsoft documents two different keys. [StoreProductQueryResult.Products](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storeproductqueryresult.products) uses the product's Store ID. [StoreAppLicense.AddOnLicenses](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storeapplicense.addonlicenses) contains valid durable licenses keyed by the [full SKU ID](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storesku.storeid), which includes the product ID and the variant. Microsoft reserves [StoreLicense.IsActive](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storelicense.isactive) for future use and documents that it always returns true. Check for the exact entry in the license map. The [license for the application](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storeapplicense.isactive) is a separate object. A [subscription also has product kind Durable](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storeproduct.productkind).

[GetUserCollectionAsync](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storecontext.getusercollectionasync) can report a signed-out user through the result's `ExtendedError`. For an [owned SKU](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storesku.isinusercollection), [CollectionData](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storesku.collectiondata) supplies [AcquiredDate](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storecollectiondata.acquireddate). This is the acquisition date of that SKU. The API description makes no promise about the first acquisition across refunds and reinstalls.

On December 29, 2026 the [offline experiment](../../research/store-access/README.md#check-a-windows-acquisition-date) ran on Windows Server Core 2022 x64. It converted a synthetic [WinRT DateTime](https://learn.microsoft.com/en-us/uwp/api/windows.foundation.datetime) to Rust system time. A click one 100 ns tick before the end still followed the custom rule. A click at the end used the free settings. The Store calls were checked at compile time only.
