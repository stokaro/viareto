# Decision: links into Safari's profiles and private windows, through its menu

Status: decided on 27 December 2026 for [#67](https://github.com/stokaro/viareto/issues/67). The feature itself is [#250](https://github.com/stokaro/viareto/issues/250).

## Question

Safari has no command line and no form of a link that names a profile or a private window. Can Viareto drive Safari's own menu, reliably enough to offer it?

## Decision

Yes, in the editions outside the App Sandbox, when the user gives the permission.

Viareto opens a window of the profile with Safari's menu, through the accessibility interface, and gives the link to that window. It names no menu title, so the language of the system does not matter. When a step fails before Safari has the link, the link opens in Safari the ordinary way, with a message.

An app in the App Sandbox cannot do it: the interface says that it is allowed, and then Safari's menu is empty. An edition from the App Store does not have the feature, and says so.

## How it works

Safari gives its menu entries and windows identifiers for assistive programs. They are the same in every language:

| What | Identifier |
| --- | --- |
| The menu File | `SafariFileMenu` |
| A new window, no profiles set up | `NewWindow?isDefaultProfile=true` |
| A new window of a profile | `NewNAMEWindow?isDefaultProfile=false`, and `true` for the first profile. The name is percent-encoded |
| A new private window | `NewPrivateWindow` |
| A window | `SafariWindow?…&UUID=…` |
| The profile of a window | `TabGroupPickerButton?Profile=NAME&Icon=SYMBOL` in its toolbar. A private window has none |
| The address field | `WEB_BROWSER_ADDRESS_AND_SEARCH_FIELD` |

```mermaid
flowchart TD
  L[A link for the profile Work] --> W{Has Safari a window of Work?}
  W -->|yes| R[Bring it to the front]
  W -->|no| M[Press the menu entry of Work]
  M --> N{A window that was not there before?}
  R --> F{Is it the main window?}
  N -->|yes| F
  F -->|yes| O[Give Safari the link]
  N -->|no| D[Open the link in Safari the ordinary way, and tell]
  F -->|no| D
```

Safari puts a link from another app into its main window, also when that is a private one. So Viareto first makes sure that the right window is the main one, and then opens the link as any app does. Writing the link into the address field works too, but once in 141 tries the field said that it had taken the link, and no page came.

The front window is also where Safari puts the links that name no profile. The first trial of the application showed them in the private window of the link before. So when a private window that Viareto has opened is in front, an ordinary one comes to the front first.

Nothing is checked after the link is given away. Whatever the answer was, the link could not be opened a second time.

## What was tried

A prototype on new machines of GitHub Actions, with Safari 27.2 on macOS 15.8.3, 26.7.3 and 27.0.1. A local server noted each page with its cookies, so it is known which profile got a link, and how often.

| Case | Result on all three |
| --- | --- |
| A profile, the first profile, a private window, without and with profiles set up | Opened in the right one. The cookies of the profiles were apart, and a private window had none |
| A profile with the name `Work Ä/ß?`, a link with a query and a fragment | Opened |
| Safari in English, German, Russian, Arabic, Japanese and Chinese | Opened, with the same identifiers |
| Safari does not run | Opened. A window of the first profile is there too, because Safari opens one when it starts |
| Fullscreen, ten windows, another app in front, Safari hidden, its settings or the panel for printing open | Opened |
| A window of the profile that is minimized | It came back, and the link opened in a tab there. With twelve minimized windows that took 7 seconds |
| A profile that is gone | Noticed after 20 ms, before anything was opened |
| The same program in the App Sandbox | `AXIsProcessTrusted` says yes, and the menu cannot be read |

Then 90 links in a row on each version, in turns into a new window, into a tab of a window that was there, and through the address field, for two profiles and a private window:

| macOS | In the right place, once | In a wrong place | Twice | Noticed as failed before the link was given away | Median time | Slowest |
| --- | --- | --- | --- | --- | --- | --- |
| 15.8.3 | 90 | 0 | 0 | 0 | 1.0 s | 1.6 s |
| 26.7.3 | 87 | 0 | 0 | 3 | 1.7 s | 4.1 s |
| 27.0.1 | 90 | 0 | 0 | 0 | 0.7 s | 2.4 s |

In the three cases the new window did not become the main one by itself. The prototype raised only windows that were there before, and none of those 90 failed. The feature should raise a new one as well.

An ordinary link needs about 0.7 seconds on these machines. When Safari has to start, it was 5 to 8 seconds.

## The permission

The user allows it under Privacy & Security. It is the permission that a rule for the title of a window needs, and [its name differs](../reference/platforms.md#the-title-of-a-window) between the versions of macOS. Apple events to Safari would need one more consent, and `make new document` has no place for a profile, so they are not used.

macOS 27.3 can limit the permission to chosen apps, and the user would have to choose Safari. The authors of [OpenIn](https://loshadki.app/openin4/) describe that for the same feature. It was not tried here: the machines had 27.0.1, and changing the settings of somebody's own Mac was out of the question.

## The list of the profiles

- The menu has the names while Safari runs. That needs the same permission.
- `SafariTabs.db` in Safari's container has the name, an identity that stays when the user renames the profile, and the symbol. macOS shows that folder only to programs with Full Disk Access, which allows far more than the feature needs.

So Viareto reads the menu and remembers the names. A rule names the profile. After it is renamed the rule finds nothing, and the link opens in Safari with a message, as for a profile of another browser that is gone.

## What speaks against it

- The identifiers are not documented. Apple can change them with any version of Safari. The feature is marked as depending on Safari's menu, and a change is noticed before the link is given away.
- The window comes to the front and the user sees it open. The link takes longer than in another browser.
- OpenIn, which has the feature since its version 4.1, had to repair it more than once.

## Other ways

| Way | Why not |
| --- | --- |
| Titles of the menu entries | They differ by language, and by the name of the profile inside of a sentence |
| Apple events | Safari's dictionary has no profiles |
| Shortcuts | No action for a profile was found. Apple's guide lists none |
| The setting "Open Links With Profile" of Safari | It is the user's, for each site, and no program can set it for one link. It works beside Viareto |
| An extension in each profile | It could open a tab in its own profile. It cannot start Safari or open the first window. Not tried |

Tab groups stay out of scope.
