# Editions and distribution

The owner chose the store channels and the price model on December 28, 2026 and the free features, trial, Mac identifier and store minimum on December 29. [#3](https://github.com/stokaro/viareto/issues/3) remains open for the outstanding product, naming and licensing decisions. The [feature ledger](../parity.md#distribution-and-licensing) tracks implementation.

## What users will get

| Platform | Channel | Price model | Installation and updates |
| --- | --- | --- | --- |
| macOS | Mac App Store | Free mode, an optional 14-day trial and a one-time purchase | Plan for a sandboxed application signed for the store and updated through it. [#40](https://github.com/stokaro/viareto/issues/40) covers the bundle and the capabilities of the sandbox. |
| macOS | [Direct download with Paddle](../../release/paddle/README.md) | Free mode, an optional 14-day offline trial and one payment for a license key | Developer ID disk image that [updates itself](updates.md#the-direct-download-for-the-mac). |
| Windows | Microsoft Store | Free mode, an optional 14-day trial and a one-time purchase | Plan for store installation and updates. The package identity, signing arrangements and supported Windows versions still need confirmation. [#179](https://github.com/stokaro/viareto/issues/179) covers incoming shares in a packaged edition. |
| Linux | [Distribution packages and portable archives](linux-packages.md) | Free, with no trial or purchase | Install the GTK or Plasma shell, or both. Packages use the distribution's libraries. Repository delivery, package signing and the update path for archives remain open in [#46](https://github.com/stokaro/viareto/issues/46). |

### Free mode in the two stores

A user can choose up to two browsers or profiles in total. For example, a personal profile and a work profile in one browser use both places. A user can also choose two different browsers. Only choices the platform supports are available. The [sandboxed Mac build](../development.md#try-the-macos-sandbox) opens profiles of [Chrome, Chromium, Brave and Vivaldi](mac-browser-profiles.md), and those of Firefox and Edge once the user has added a script.

In both stores and the direct Mac download, a user can start 14 days of full access in Settings. Settings shows the end date and says when the trial has ended. Without a purchase, the two-choice limit returns and custom rules become inactive. Links open without trial reminders.

The direct download keeps the trial date on the Mac and unlocks with a key by email. Its trial and purchase are independent of the Mac App Store.

A one-time purchase removes the two-choice limit and enables custom rules. [#47](https://github.com/stokaro/viareto/issues/47) covers the store implementation. A link must still open while a purchase is pending, offline or after a refund. Keep the saved choices and rules so restoring a purchase can make them available again. Never prompt for payment while handling a link.

The Linux application and CLI have neither limit and no purchase flow. The purchase price is undecided. The reference application's twelve-hour reminder describes the reference only. The [purchase proposal](store-purchases.md) and [local experiments](../../research/store-access/README.md) cover how to restore a purchase and keep the router available while waiting for the store.

## What the repository builds today

- The [macOS development disk image](../development.md#package-for-macos) has a universal application. Ordinary CI has no developer signature. A maintainer can explicitly request a separate signing and notarization check. That workflow keeps a verification report. The signed image stays on the temporary runner. A tag push does not request signing. The development image has no purchase controls. Never distribute it as the paid download.
- A [Windows installer and an archive](windows-packages.md) already exist. The decision to sell through the Microsoft Store leaves open whether either download will be offered to users outside the store, with which features, signature, terms and update path.
- The [Linux packages](../development.md#packages-for-linux) are tested on both architectures. CI artifacts are development builds. A package repository and a portable updater would need their own delivery and verification. The [offline update trial](updates.md) compares options for the archives.
- The [sandboxed macOS development build](../development.md#try-the-macos-sandbox) has its own entitlements and a separate build directory. It exercises restrictions without a developer identity.
- The [package for the Mac App Store](../development.md#package-for-the-mac-app-store) has the free mode, the trial and the [purchase](store-purchases.md#what-is-built). The [Paddle package](../../release/paddle/README.md) has a separate offer and offline activation. Other builds are unrestricted. The Microsoft Store edition exists only in [tests](../development.md#trying-free-mode-in-tests). The workflows here do not submit applications, sell licenses or publish releases.

## Public names and development identifiers

The [property lists](../../apps/viareto/macos) use `com.stokaro.viareto` for macOS and append `.safari`, `.share` and `.shortcuts` for the extensions. The Mac App Store version keeps this identifier and targets macOS 13.0 for the entire application, including its helper and extensions ([#406](https://github.com/stokaro/viareto/issues/406)). The sandbox build hosts its own actions and uses no separate Shortcuts extension. The ordinary development build keeps its 12.0 minimum with the separate Shortcuts extension at 13.0. On Windows, [registration](../../crates/system/src/windows/registration.rs) uses `Stokaro.Viareto` as an AppUserModelID. The MSI and the archive have no MSIX identity. The [development MSIX](windows-packages.md#msix-for-development) uses `Viareto.Development` for tests only. Partner Center still has to assign the store identity. The [Linux packages](linux-packages.md) use `com.stokaro.viareto` for the desktop entry and AppStream and ship `viareto`, `viareto-gtk` and `viareto-plasma`.

Plan for one installed copy per Mac. Replace the previous copy when changing editions, since [AppKit](../reference/platforms.md#becoming-the-default-browser) can choose between copies with the same identifier. Both branches of the build can exist in the target directory for verification. Check the actual store registration before the first upload. [App Store Connect](https://developer.apple.com/help/app-store-connect/reference/app-information/app-information/) fixes the identifier after that upload. The decision does not reserve a name or register an application.

On December 28, 2026, the [Apple catalog](https://performance-partners.apple.com/search-api) returned no Mac applications for either the [name](https://itunes.apple.com/search?term=viareto&media=software&entity=desktopSoftware&country=US&limit=80) or the [bundle identifier](https://itunes.apple.com/lookup?bundleId=com.stokaro.viareto&entity=desktopSoftware&country=US) in the US, Czech, German and UK storefronts. The same two queries with a known Mac application, Velja, found it in all four. This checks published listings in those storefronts only. It cannot establish whether a name is reserved.

On December 29, 2026, the public [Microsoft Store search](https://apps.microsoft.com/search?query=Viareto&hl=en-US&gl=US) showed 40 titled results for Viareto in the US and 39 each in the Czech, German and UK storefronts. The 157 entries covered 97 distinct product pages. No title contained the name after Unicode NFKD normalization, case folding and removal of nonalphanumeric characters. A [control search](https://apps.microsoft.com/search?query=Microsoft+PowerToys&hl=en-US&gl=US) returned Microsoft PowerToys first in all four storefronts. This checks only the results shown by the English website.

On December 29, 2026, the package lists for AArch64 and x86_64 on Debian 13 (main), Ubuntu 24.04 and 26.04, Fedora 45 and openSUSE Tumbleweed had 222,245 distinct names between them. The lists came from [`apt-cache dumpavail`](https://manpages.debian.org/trixie/apt/apt-cache.8.en.html), [`dnf5 repoquery --available`](https://dnf5.readthedocs.io/en/latest/commands/repoquery.8.html) and [`zypper packages`](https://manpages.opensuse.org/Tumbleweed/zypper/zypper.8.en.html) after refreshing the indexes. All ten lists included `curl`, `git`, `keepassxc` and `xdg-utils`. None contained `viareto` anywhere in a package name, ignoring case. The [Flathub index](https://flathub.org/api/v2/appstream) listed 3,472 distinct application identifiers, including `org.mozilla.firefox` and `org.keepassxc.KeePassXC`. None contained `viareto` either. These checks cover published names in those lists only. They reserve no name and say nothing about trademark rights.

In the [Czech Industrial Property Office exports](https://isdv.upv.gov.cz/webapp/webapp.pubsrv.seznam?pid=12) through December 28, 2026, the same search as for Microsoft Store titles found no `viareto` in 583,367 nonempty `MarkSignificantVerbalElementText` fields. It found `skoda` in 394. The count includes repeated records in the full export and the changes. It covers CZ and historical CS records only. [#3](https://github.com/stokaro/viareto/issues/3) gives the file counts and exclusions. Similar names, images and registrations in other markets need separate review.

Check the name and identifiers in [App Store Connect](https://developer.apple.com/help/app-store-connect/create-an-app-record/add-a-new-app) and [Partner Center](https://learn.microsoft.com/windows/apps/publish/partner-center/manage-app-name-reservations) before choosing the final identities. The trademark review in the intended markets remains open.

## What is left to decide

| Question | Where to follow it |
| --- | --- |
| What does the purchase cost and how is it restored? Does it carry between stores? | [#3](https://github.com/stokaro/viareto/issues/3) for decisions and [#47](https://github.com/stokaro/viareto/issues/47) for implementation |
| Which Windows package identity and minimum Windows version will the store use? Are the names available in the target markets? | [#3](https://github.com/stokaro/viareto/issues/3), including the store and trademark checks |
| Which Windows and Linux downloads will be offered? After choosing the channels, decide whether any of them need a built-in updater. | [#3](https://github.com/stokaro/viareto/issues/3) and [#46](https://github.com/stokaro/viareto/issues/46) |
| What are the final source licenses, the terms for buyers and the rights contributors grant? | [The licensing proposal](licensing.md) and [#3](https://github.com/stokaro/viareto/issues/3) |

The store price model leaves the existing licenses and contribution terms unchanged. A future purchase or reminder must never delay opening a link. The sandboxed build must tell the user which browser capabilities it can actually provide.
