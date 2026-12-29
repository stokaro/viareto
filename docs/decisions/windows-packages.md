# Decision: an MSI for one user and an archive for Windows

Status: decided on 24 December 2026 for [#41](https://github.com/stokaro/viareto/issues/41). The technology is the one that the owner chose for ArcForge on 9 December 2026. The [Microsoft Store edition](editions.md) is planned. The signature and distribution of the installer and archive outside the store remain open in [#3](https://github.com/stokaro/viareto/issues/3).

## Decision

`cargo xtask package` makes two files for x64 and for ARM64:

| File | For |
| --- | --- |
| `viareto-VERSION-TARGET-unsigned.msi` | The installer |
| `viareto-VERSION-TARGET-unsigned.zip` | The same files, to use without an installation |

Both have the two programs, the icon for the notices, the files of WinUI, the licenses and the build information. Nothing else has to be on the computer.

## The installer

- **WiX 5.0.2 makes the MSI.** From version 6 on, WiX asks for a fee from those who sell a program. `xtask` downloads the package, compares its checksum and runs it from there. Nothing of WiX is in the MSI: no dialogs and no library for its actions.
- **For one user, without an administrator.** The files go to `%LOCALAPPDATA%\Programs\Viareto`. An installation for all users is refused. The registration as a browser belongs to the user, and Viareto writes it there itself, so a second one for the computer would put Viareto into the list twice. [#56](https://github.com/stokaro/viareto/issues/56) can change that.
- **The registration is the program's own.** The program and the installer read the same list, `crates/system/windows/registration.json`. Viareto is in Default apps before its first start.
- **An update replaces everything in one transaction.** The old version goes first, and comes back if something fails. A build of the same version replaces the one before it; a lower version is refused.
- **A running Viareto ends and comes back.** Without windows, Windows Installer does that through the Restart Manager. With windows it would ask the user to close Viareto, so the installer ends it before that (`viareto.exe --before-update`) and starts it again afterward. One that is still starting has no window that could hear this, so the command looks for the processes of the program and waits until there are none.
- **Before a removal Viareto cleans up after itself.** The installer starts `viareto.exe --before-removal`. It ends the running application, takes its entry for the start at login away, and asks whether the settings may go. The question also names the browser from before Viareto, because Windows asks for one at the next link. With `/qn` and `/passive` they stay without a question, unless `DELETESETTINGS=1` is on the command line.

The installer does not put `viareto-cli` on the `PATH`.

## The programs

- They link the C runtime. The files of WinUI use only the part of it that belongs to Windows 10. `package` reads the imports of every file and fails when one of them needs a library of Visual C++.
- `viareto.exe` is a program without a console. A click starts it, and no window of its own appears.
- Both have a version resource, and the application an icon. The build scripts write the resource file themselves (`release/windows/resource.rs`), so the code for Windows can be checked on another system.

## MSIX for development

For [#179](https://github.com/stokaro/viareto/issues/179) the share dialog needs an application with a [package identity](https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/integrate-sharesheet-receive). [#355](https://github.com/stokaro/viareto/issues/355) adds [a separate build](../development.md#msix-for-development) so development can start before a store identity is available. The MSI and the archive keep their existing registration and files.

The [application entry](../../release/windows/AppxManifest.xml) declares a packaged classic desktop application at `mediumIL` with `runFullTrust`. This [trust level](https://learn.microsoft.com/en-us/windows/msix/msix-containerization-overview) lets the application use ordinary desktop APIs under the current account. Windows can still redirect files and registry keys. Access to browser data, registration and external browser launches need checks after installation. Store approval of restricted capabilities remains open.

The name `Viareto.Development` and Microsoft's [unsigned publisher marker](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package) belong only to the Windows 11 test package. The [four version numbers](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/package-identity-overview) start with 1 and continue with the three numbers of the program. For example, `0.1.0-dev` gives `1.0.1.0`. The build information contains the exact version and commit. This numbering is local to the test identity. The Microsoft Store needs its own identity, version policy, review and distribution arrangements under [#3](https://github.com/stokaro/viareto/issues/3).

## Other ways

| Way | Why not |
| --- | --- |
| Inno Setup, NSIS | Outside of Windows Installer: no transaction, and administrators cannot distribute it the way they do with an MSI |
| MSIX as the only Windows package | The installer and portable archive also need to work without package identity. The separate development package exercises the format planned for the Microsoft Store. |
| The dialogs of WiX | Old, blurred on a screen with a high density, and they need a library in the MSI |
| The WinUI runtime from Microsoft's installer | One more installation, with rights of an administrator on some computers. See [the toolkit](ui-toolkit.md#winui-3-from-rust) |
