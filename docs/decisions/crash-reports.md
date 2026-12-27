# Decision: no crash service

Status: decided on 27 December 2026 for [#49](https://github.com/stokaro/viareto/issues/49). The owner can change it; then [the page about privacy](../privacy.md) has to change first.

## Question

The reference sends crash reports to a service. Should Viareto, when the user allows it?

## Decision

No. A crash leaves a note on the computer, and [the report](../privacy.md#the-report) has it. The user reads the report and sends it with an issue, or does not.

## Why

- **The promise is simple today.** The only request that Viareto makes on its own is the expansion of a short link. A second one, also one that is off, is a second thing to trust in a program that sees every link.
- **A report of a crash can have a link in it.** The message of a panic, the memory of the process and the arguments on its stack can. A service that takes minidumps gets all of that, and nothing on our side can be sure to remove it.
- **A service is a third party.** It gets the IP address of the user with each report. Whoever runs Viareto would need a contract with it about personal data, a time after which reports go, and an answer when somebody asks for theirs. There is nobody to do that work.
- **The note has what helps most.** It names the line of the source code, and for a failed `unwrap` that of whoever called it. What a service adds is the way there and how often it happens. The way there is missing in the packages, because they are stripped (tried on macOS 27.3 and Debian 13: the line stays, the names of functions go). When a line alone does not explain a mistake, the note can get the addresses, and we would keep the names for each release.

## Other ways

| Way | Why not |
| --- | --- |
| Sentry or a service like it | See above. Its libraries would also be in every build, or the MIT builds would differ from the others |
| The same software on a server of our own (Sentry, GlitchTip) | The same questions about personal data, and a server to run |
| Crashpad or Breakpad with an upload | Minidumps have the memory of the program |
| The reports of the App Store and of Windows | The stores collect them for the editions they sell, by the choice of the user in the system. Nothing in Viareto is needed for that |

## What this means for the issue

"Off by default" and "no request with it off" hold because there is no code that could make one. The user is told once after a crash, in the menu, and the message says how to help.
