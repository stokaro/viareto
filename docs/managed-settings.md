# Settings that an organization manages

An organization can give its computers rules and settings for Viareto, with the tools that it uses for everything else. This page is for those who manage the computers. A user on such a computer sees the managed rules at the top of the list and a lock at each managed setting, and can still have rules of their own. Without managed settings nobody sees any of this.

Viareto asks no server for its policies. It reads them from the place that the system has for such things, and a management tool puts them there.

## The policies

The names are the same on every system, and so are the formats of the lists and objects: those of the [settings file](settings.md#format).

<!-- policies: written by cargo xtask policies-sync -->

| Policy | Value | What it does |
| --- | --- | --- |
| `Organization` | Text | Viareto shows this name beside everything that the organization has set. |
| `Rules` | List or object | A list of rules in the format of the settings file. They come before the rules of the user, who sees them and cannot change them. A rule needs no "id". |
| `Settings` | List or object | An object with parts of the settings file, such as {"links": {"open_protected": true}}. Every option in it is locked. The other options stay with the user. |
| `Recommended` | List or object | An object like the one for locked settings. It takes the place of Viareto's own defaults, until the user chooses something else. |
| `AllowScripts` | Yes or no. Yes when it is not set | When this is off, the script for every link and the scripts in rules of the user do not run. |
| `AllowAutomations` | Yes or no. Yes when it is not set | When this is off, a rule of the user cannot run a program, a script file or a shortcut. Its links open in the primary browser. |
| `AllowLaunchArguments` | Yes or no. Yes when it is not set | When this is off, browsers start without the arguments that the user has given them, and without those in rules of the user. |
| `AllowExpansion` | Yes or no. Yes when it is not set | When this is off, Viareto asks no shortening service where a link leads. It then makes no network request at all. |
| `AllowHistory` | Yes or no. Yes when it is not set | When this is off, Viareto keeps no history of opened links and does not remember the last choice for a site. |
| `AllowSettingsFolder` | Yes or no. Yes when it is not set | When this is off, the user cannot keep the settings in a folder for several computers. |

<!-- /policies -->

- **A rule** has the fields of a rule in the settings file. `viareto-cli rules export` prints rules that somebody has made in the editor. It needs no `id` and cannot have `modes`, because the modes belong to the user. A program or launch arguments in it need no consent.
- **Two levels.** `Settings` are mandatory: the option is locked. `Recommended` takes the place of a default of Viareto: it counts until the user changes the option, and a value that the user has chosen before stays.
- **What can be set.** `primary`, `alternative`, `alternative_key`, `browsers`, and every option of `picker`, `tray`, `default_browser`, `notices`, `links`, `clipboard`, `shortcuts`, `history` and `apps`. A locked primary browser counts in every mode, and nobody can put another one in its place for a while.
- **What the user can always do.** Hold the key for the alternative browser, choose another browser in the picker when a rule asks, and copy a link into any browser. The rules are a help, not a barrier. To keep a site out of a browser, use the policies of that browser.

A program of the organization that has its own browser profile is the usual case. Its name on the disk, such as `Profile 1`, can differ between two computers. Make the profile with the management tool of the browser, or use a whole browser as the destination.

## Where the policies are

| System | Place |
| --- | --- |
| macOS | The preference domain `com.stokaro.viareto` in a configuration profile. macOS writes it to `/Library/Managed Preferences`. A value that the user has written with `defaults` does not count. One for the user comes before the same one for the computer |
| Windows | `Software\Policies\Stokaro\Viareto`, for the computer (`HKLM`) or for the user (`HKCU`). The value for the computer comes first |
| Linux | Every file that ends with `.json` in `/etc/viareto/policies`, in the order of their names. A policy in a later file replaces the one before it, and lists of rules follow each other |

Viareto reads them when it starts, with each link and when one of its windows opens. A restart is not needed.

To try policies without a management tool, put them as `managed.json` into a folder and start the program with `VIARETO_DATA_DIR` set to it. The settings of the user are left alone then.

### macOS

[`viareto.mobileconfig`](../release/policies/viareto.mobileconfig) is an example. Change the two `PayloadUUID`, the identifiers and the content, and give it to your management tool. Most tools can also take the domain and a property list with the policies.

### Windows

Copy [`viareto.admx`](../release/policies/viareto.admx) to `C:\Windows\PolicyDefinitions`, or to the central store of the domain, and [`en-US\viareto.adml`](../release/policies/en-US/viareto.adml) to the folder `en-US` there. The editor for group policies then has the category Viareto under Administrative Templates. Rules and settings are JSON in a list of lines (`REG_MULTI_SZ`); one text (`REG_SZ`) works too. "Allow…" is a number, 1 or 0.

Other tools can [take in the same template](https://learn.microsoft.com/en-us/windows/client-management/win32-and-centennial-app-policy-configuration) or write the registry.

### Linux

[`viareto.json`](../release/policies/viareto.json) is an example. The file belongs to root, and everybody has to be able to read it.

## A mistake

A layer with a mistake in it does not count at all: half the rules of an organization can be worse than none. That is JSON that cannot be read, a value of the wrong kind, or a rule that could never match. The settings of the user go on alone. A message in the menu, the page Diagnostics and `viareto-cli doctor` say what is wrong.

A policy, an option or a condition that this version does not know is no such mistake. The rest counts, and the diagnostics name what was left out. So a new policy can come before the update of Viareto.

`viareto-cli policies` prints what counts on a computer, and `--json` the same for a script. `viareto-cli rules test LINK` and the log say when a managed rule has decided about a link, and `viareto-cli rules list` marks them.

## Installing without a question

| System | Command |
| --- | --- |
| macOS | There is no package for management tools yet, see [#40](https://github.com/stokaro/viareto/issues/40) |
| Windows | `msiexec /i viareto-VERSION-TARGET.msi /qn`, as the user. The [installer](decisions/windows-packages.md) is for one user and needs no administrator. In Intune, choose the install behavior "User" |
| Linux | Install the [common package and the matching shell](decisions/linux-packages.md#installing-the-packages) together, for example `apt install ./viareto_VERSION_ARCH.deb ./viareto-gtk_VERSION_ARCH.deb` |

## Making it the default browser

No system lets a program do this behind the back of the user, and Viareto does not try. The administrator has a way on two of them:

- **Windows.** The policy "Set a default associations configuration file" names an XML file with an entry for each scheme. Windows applies it when somebody signs in, and [from Windows 11, version 22H2,](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-applicationdefaults) `Suggested="true"` with a `Version` applies it only once, so that the user can choose another browser later:

  ```xml
  <?xml version="1.0" encoding="UTF-8"?>
  <DefaultAssociations Version="1">
    <Association Identifier="http" ProgId="ViaretoURL" ApplicationName="Viareto" Suggested="true" />
    <Association Identifier="https" ProgId="ViaretoURL" ApplicationName="Viareto" Suggested="true" />
  </DefaultAssociations>
  ```

  Viareto has to be installed for the user before that sign-in.
- **Linux.** The [specification for default programs](https://specifications.freedesktop.org/mime-apps-spec/latest/) has a file for the whole computer. A choice of the user comes before it:

  ```ini
  # /etc/xdg/mimeapps.list
  [Default Applications]
  x-scheme-handler/http=com.stokaro.viareto.desktop
  x-scheme-handler/https=com.stokaro.viareto.desktop
  ```

- **macOS.** Apple's guide for deployment has no key for the default browser. The user confirms the question of macOS once, after "Make Default…" in the settings or in the welcome window.

## What was checked

On 27 December 2026:

- **Windows Server 2025.** The template in the local editor for group policies: the ten policies with their descriptions, "Disabled" for the scripts, a name, and rules that were typed as JSON. `viareto-cli policies` and `viareto-cli rules test` then had them from the registry. Values that were written into the registry directly, also on Windows 11 for ARM64.
- **macOS 15 and 26.** The payload of the example, copied to the place where macOS keeps what a profile has set. The same preference written by the user did not count.
- **Debian 13.** The example in `/etc/viareto/policies`, read by an ordinary user.

Not tried: a management tool (a domain, Intune, Jamf), the template in Intune, and the file with default associations for a Viareto that is installed for one user. A report about any of them is welcome.
