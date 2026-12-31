# Decision: browser profiles in the sandboxed Mac application

Status: decided and built on December 31, 2026, for [#447](https://github.com/stokaro/viareto/issues/447) and [#448](https://github.com/stokaro/viareto/issues/448). App Review has not seen it.

## Question

The Mac App Store takes only applications in the App Sandbox. There the system drops the launch arguments that say which profile of a browser gets a link. How can a link still open in the profile that the user has chosen?

## Decision

1. **Chrome, Chromium, Brave and Vivaldi get the link in a file that names the profile.** Nothing has to be installed. The user allows Viareto to read the folder of the browser, so that the list has the names and the pictures.
2. **Firefox and Edge need a script that the user adds.** No other way was found that works while Firefox runs. The script also brings back private windows, new windows and launch arguments. It stays optional, and a link without it opens in the browser as before.
3. **No separate helper application.** It would need a signed download outside the store.

## The file

Chromium has a file for a link on the desktop, with the extension `crwebloc`. It is a property list with the address (`URL`) and the folder of the profile (`CrProfile`). [Chromium opens the link in that profile](https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/app_controller_mac.mm), and in the one used last when the profile is gone. The sources have had it since version 126.

```mermaid
flowchart TD
  L[A link for the profile Work] --> K{Does the registry say that this browser opens the file?}
  K -->|no| F[Open the link in the browser without a profile, and tell]
  K -->|yes| D{Does the installed version declare the file?}
  D -->|no| F
  D -->|yes| W[Write the file into the container]
  W --> O[Give the file to the browser]
  O -->|refused by macOS| F
  O -->|taken| P[The browser opens the link in Work]
```

The declaration alone is not enough. Edge has it from Chromium and downloads the file instead. The link would be lost and nobody would know. So [the registry of browsers](../../crates/core/data/browsers.json) names the browsers where somebody has tried it.

The browser reads the file after macOS has reported a success. Viareto keeps the file for ten minutes, because a browser that starts for the first time can wait for an answer of the user. Only the user can read it, and its name says nothing about the link.

## What was tried

A small program in the App Sandbox sent ten links to three profiles on new machines of GitHub Actions. The first link had to start the browser. Each profile had its own language, and a local server noted which language asked for which page. The tenth link named a profile that does not exist.

| Browser | macOS | Links in the right profile, once |
| --- | --- | --- |
| Chrome 159 | 15.8.3 and 26.7.3 | 9 of 9 on each |
| Chrome for Testing 159, already running | 27.3 | 9 of 9, twice |
| Chrome Beta 161, Dev 162 and Canary 162 | 26.7.3 | 9 of 9 each |
| Brave 159, Beta 159 and Nightly 160 | 26.7.3 | 9 of 9 each |
| ungoogled-chromium 159 | 26.7.3 | 9 of 9 |
| Edge 159 | 26.7.3 | None. It downloads the file |
| Vivaldi 8.3 | 26.7.3 | 8 of 8 to two profiles, after each had shown its welcome page |
| Opera 142 | 26.7.3 | Not sent. It does not declare the file |

Vivaldi shows a welcome page in each new profile and forgets the link that came with it, with a file and with launch arguments alike. A first run with new profiles therefore opened only 4 of 9. Whoever has used a profile has seen that page.

A running Chrome for Testing asked for the page about 0.1 seconds after the click on macOS 27.3.

## Other ways

| Way | Result |
| --- | --- |
| Launch arguments, through AppKit or `/usr/bin/open` | macOS reports a success, and the browser gets no argument. Tried on 27.3 |
| An environment variable. Firefox would take the folder of a profile from `XRE_PROFILE_PATH` | The sandbox drops it as well. Tried on 27.3 |
| [A script of the user](https://developer.apple.com/documentation/foundation/nsuserunixtask) in `~/Library/Application Scripts` | Works, see below |
| A helper application from a website, [as OpenIn has it](https://loshadki.app/openin-helper4/) | It would work. It needs a second download, a Developer ID signature and updates of its own |
| Apple events | [The dictionary of Chrome](https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/ui/cocoa/applescript/scripting.sdef) shows the profile of a window and cannot open one. A sandboxed application also needs an exception for each browser. Not tried |
| The menu of the browser, as for [Safari](safari-profiles.md) | The sandbox does not let an application use the menu of another one |
| The extension of Viareto in each profile | It cannot start a browser or open the first window of a profile. Not tried |
| The setting of the browser itself | Safari can keep a website in a profile, and Edge has a profile for links from other apps. Neither is a choice for one link |

## The script

```sh
#!/bin/sh
exec /usr/bin/open "$@"
```

That is all it does, apart from a comment for whoever finds it. The system runs a script from the folder `~/Library/Application Scripts/com.stokaro.viareto` outside the sandbox. An application can read that folder and not write to it. After the user had confirmed the folder in an open panel, a sandboxed test program could save a script there and make it executable. The script then ran and passed on every argument unchanged, among them one with quotes and `$(id)`. Tried on macOS 15.8.3 and 26.7.3. The installed sandbox build then opened links in two profiles of Firefox and in one of Edge on both systems, each once, [with the real browsers](../../xtask/src/check-browser-profiles.sh). Private windows of Chrome and Firefox, a new window and an argument of the user went through the script as well. So the user needs neither the Finder nor a terminal: "Add Script…" on the page Browsers opens the panel in the right folder.

- Viareto runs only its own script. It compares the whole file before each start, and one that was changed counts as missing.
- Each argument stays one argument. The shell reads none of them, so a link cannot become a command.
- Viareto waits a minute for the script. After that the browser can have the link, so it does not open a second time.
- Chrome, Chromium, Brave and Vivaldi keep the file for a plain link to a profile, also when the script is there. That way is faster and takes no rights.
- The user removes the script in the Finder. Viareto cannot delete it, because it can write to that folder only right after the panel.

An earlier trial on macOS 27.3 sent eight links to two running profiles of Firefox 162 this way. Each came once and in the right profile. The median time to the first request was 0.6 seconds, and 0.3 seconds without the script.

Why it is optional:

- The script runs with all rights of the user. It gets the whole address of the link.
- [The review guidelines](https://developer.apple.com/app-store/review/guidelines/) forbid an application to install code that adds functions (2.4.5 and 2.5.2). They do not mention scripts that the user adds. Velja is in the store and has used such a script. That is a precedent and no promise.
- If a reviewer objects, the script can go and Chrome keeps its profiles.

## What is open

- A build with the signature of the store, and what App Review says.
- macOS 13 and 14 were not tried.
