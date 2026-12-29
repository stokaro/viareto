# Editions and distribution

The owner chose the store channels and the price model on December 28, 2026. [#3](https://github.com/stokaro/viareto/issues/3) remains open for the outstanding product, naming and licensing decisions. The [feature ledger](../parity.md#distribution-and-licensing) tracks implementation.

## What users will get

| Platform | Channel | Price model | Installation and updates |
| --- | --- | --- | --- |
| macOS | Mac App Store | Free mode and a one-time purchase | Plan for a sandboxed application signed for the store and updated through it. [#40](https://github.com/stokaro/viareto/issues/40) covers the bundle and the capabilities of the sandbox. |
| Windows | Microsoft Store | Free mode and a one-time purchase | Plan for store installation and updates. The package identity, signing arrangements and supported Windows versions still need confirmation. [#179](https://github.com/stokaro/viareto/issues/179) covers incoming shares in a packaged edition. |
| Linux | [Distribution packages and portable archives](linux-packages.md) | Free, with no trial or purchase | Install the GTK or Plasma shell, or both. Packages use the distribution's libraries. Repository delivery, package signing and the update path for archives remain open in [#46](https://github.com/stokaro/viareto/issues/46). |

The two store editions let someone start for free and make a single purchase to unlock more. The free limits, the purchase price and any additional evaluation period are undecided. The reference application's twelve-hour reminder describes the reference only. The Linux application and CLI have no purchase flow.

## What the repository builds today

- The [macOS development disk image](../development.md#package-for-macos) has a universal application. Ordinary CI has no developer signature. A maintainer can explicitly request a separate signing and notarization check. That workflow keeps a verification report. The signed image stays on the temporary runner. A tag push does not request signing. This keeps the signed public application on the store channel.
- A [Windows installer and an archive](windows-packages.md) already exist. The decision to sell through the Microsoft Store leaves open whether either download will be offered to users outside the store, with which features, signature, terms and update path.
- The [Linux packages](../development.md#packages-for-linux) are tested on both architectures. CI artifacts are development builds. A package repository and a portable updater would need their own delivery and verification.
- The [sandboxed macOS development build](../development.md#try-the-macos-sandbox) has its own entitlements and a separate build directory. It exercises restrictions without a developer identity.
- Both store editions still need implementation and store review. The workflows here do not submit applications, sell licenses or publish releases.

## Public names and development identifiers

The [property lists](../../apps/viareto/macos) use `com.stokaro.viareto` for macOS and append `.safari`, `.share` and `.shortcuts` for the extensions. The development application declares macOS 12.0 and Shortcuts declares 13.0. On Windows, [registration](../../crates/system/src/windows/registration.rs) uses `Stokaro.Viareto` as an AppUserModelID. The MSI and the archive have no MSIX identity. The [development MSIX](windows-packages.md#msix-for-development) uses `Viareto.Development` for tests only. Partner Center still has to assign the store identity. The [Linux packages](linux-packages.md) use `com.stokaro.viareto` for the desktop entry and AppStream and ship `viareto`, `viareto-gtk` and `viareto-plasma`.

On December 28, 2026, the [Apple catalog](https://performance-partners.apple.com/search-api) returned no Mac applications for either the [name](https://itunes.apple.com/search?term=viareto&media=software&entity=desktopSoftware&country=US&limit=80) or the [bundle identifier](https://itunes.apple.com/lookup?bundleId=com.stokaro.viareto&entity=desktopSoftware&country=US) in the US, Czech, German and UK storefronts. The same two queries with a known Mac application, Velja, found it in all four. This checks published listings in those storefronts only. It cannot establish whether a name is reserved.

Check the name and identifiers in [App Store Connect](https://developer.apple.com/help/app-store-connect/create-an-app-record/add-a-new-app) and [Partner Center](https://learn.microsoft.com/windows/apps/publish/partner-center/manage-app-name-reservations) before choosing the final identities. The public Microsoft Store search returned the same page for both the name and a known application, so it gave no usable result. The trademark review in the intended markets remains open.

## What is left to decide

| Question | Where to follow it |
| --- | --- |
| What does the free mode include, what does the purchase unlock, what does it cost and how are purchases restored? Does a purchase carry between stores? | [#3](https://github.com/stokaro/viareto/issues/3) for decisions and [#47](https://github.com/stokaro/viareto/issues/47) for implementation |
| Which identifiers and minimum operating systems will the stores use? Are the names available in the target markets? | [#3](https://github.com/stokaro/viareto/issues/3), including the store and trademark checks |
| Which direct downloads, if any, need their own signed updates? | [#3](https://github.com/stokaro/viareto/issues/3) and [#46](https://github.com/stokaro/viareto/issues/46) |
| What are the final source licenses, the terms for buyers and the rights contributors grant? | [The licensing proposal](licensing.md) and [#3](https://github.com/stokaro/viareto/issues/3) |

The store price model leaves the existing licenses and contribution terms unchanged. A future purchase or reminder must never delay opening a link. The sandboxed build must tell the user which browser capabilities it can actually provide.
