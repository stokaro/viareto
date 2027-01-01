# Checking a trial or a one-time purchase

In [both store editions](editions.md#free-mode-in-the-two-stores), a user can choose two browsers or profiles in total for free. A user can try all features for 14 days. A one-time purchase unlocks more choices and custom rules permanently. The Mac App Store edition is built ([#457](https://github.com/stokaro/viareto/issues/457)). For the Microsoft Store this is a proposal for [#47](https://github.com/stokaro/viareto/issues/47).

## What is built

The [adapter](../../crates/platform-macos/store/Store.swift) is a small class in Swift, because StoreKit 2 has no other interface. StoreKit 1 could be called from Rust, but Apple has deprecated it, and its receipts need code of our own that reads and verifies them. The application looks for the class by its name, so no other build has to link it. `cargo xtask store-package` turns on the feature `mac-app-store`. Both Mac packaging commands set `cfg(sells)` when linking their respective adapters. Ordinary development builds have no purchase controls.

The [Paddle download](../../release/paddle/README.md) uses the [offline verifier](../../crates/platform-macos/store/Paddle.swift). When the user presses "Start 14-Day Free Trial", it saves the Mac's current date and time in `UserDefaults`. Sandbox and live builds keep separate start dates. The same [trial clock](../../apps/viareto/src/trial.rs) counts 336 hours from that date across restarts. The trial works offline without an account or a price request. A local date cannot reliably prevent a reset if the user clears preferences or changes the clock.

"Buy Online…" opens a fixed page through the same browser selection as Help. A completed Paddle transaction allows the delivery service to issue a signed key. The app verifies the Ed25519 signature on paste and at launch with the public key embedded at build time. The signature covers the format version, app, environment and a random license ID. The issuer and its private keys stay outside this repository. A key for a different product or environment cannot unlock Viareto. This edition has no StoreKit calls, activation server or automatic refund revocation.

### Mac App Store

What the account may use and what the settings show are separate. [`Edition`](../../apps/viareto/src/edition.rs) decides about links. [`Shop`](../../apps/viareto/src/shop.rs) has the price and the last answer.

- **The first moments.** A link can be the reason of the start. The adapter remembers when the store confirmed the purchase the last time and when the trial began, and says so before the first link. This is in the preferences of the application, not in the settings. Then it asks the store.
- **An empty answer proves nothing.** The store can come back without the purchase, for example while nobody is signed in or right after the sale. Only a transaction with a date of revocation takes the access away at once. Without any answer it ends after 30 days.
- **One question for both products.** `Transaction.latest(for:)` has the refund too, so a refund while Viareto did not run counts at the next start. `currentEntitlements` only leaves it out.
- **The date of the trial** is from a computer of Apple. A clock that is up to a day slow does not end the trial at its beginning. Somebody can still get more days by setting the clock back within the 14 days. That is accepted.
- **An approval** by a parent can take days. While Viareto runs there is no second offer. After a restart the offer is there again, because the store does not tell about a waiting request. Buying again costs nothing twice: the App Store sells a non-consumable once for each account.
- **The actions of Shortcuts** run the command-line program, which does not know the purchase. So the application looks at each command first. In the free mode a link for a browser outside the pair goes to the picker, as with a `viareto:` link, and an action does not start such a browser. A command without a destination would ask the rules, so it goes to the picker as well. The application writes the command anew from the parts that it knows. The program inside the application starts only in its sandbox, so nobody can run it past this from a terminal. The one that somebody builds from the source is free.
- **The program in a terminal.** `viareto --resident` does not exist in this edition, because it would take the clicks without the application. `viareto LINK` without a running application uses what the store said the last time.
- **What stays possible.** Somebody can write a date into the preferences of the application by hand and has everything until the 30 days are over. A signature against that would only stop people who can build the application from its public source.

`xtask/src/check-store.sh` tries the adapter with the local store of Xcode, and `xtask/src/check-store-app.sh` the application with it. The products are `com.stokaro.viareto.full` and `com.stokaro.viareto.trial`. [The test configuration](../../xtask/src/check-store/Local.storekit) has them with a price for the test.

## Keep a click independent of the store

Handle the purchase in the store edition of the desktop application. At startup, listen for changes and read the store's current information in the background. Only an explicit purchase or restore action can lead to store UI. If the store is slow or unavailable, let a click go through the normal router immediately. Never retry a link when the purchase status changes.

Keep two facts separate. One is whether the store has confirmed ownership. The other is whether a purchase is waiting for approval. A read that shows no purchase while approval is pending cannot tell us whether someone declined it. Prevent a second purchase during that wait. After a definitive approval, denial or revocation, discard late answers to earlier requests. A network error or a result that cannot be verified grants nothing and is no reason to revoke an existing verified purchase.

In the [restart experiment](../../research/store-access) the simulated store remembers a pending request for the same account. That fact prevents a second offer and grants no access. Each adapter still needs a way to recognize a pending purchase after restart and to recover if the store never reports a decision.

When the store confirms an account change, start a new session, drop the previous state and ignore replies and events from its old listener. A local session number suffices for that comparison. The [test model](../../research/store-access) simulates this notification. The store adapters still need to establish how to recognize the change.

Leave the entitlement with the store. A settings export, shared folder, import or reset cannot move or revoke it. Give the store no link, browser choice, rule, history or script. Keep transaction details out of diagnostics. The CLI, the core and Linux need no store client. The store edition still needs a privacy review of its actual requests before it ships.

## Start a trial in Settings

The user chooses whether to start the trial in General. Show its duration, the two choices and suspended custom rules afterward. There is no automatic charge. Keep the end time and the notice that access ended in Settings. Opening a link must never trigger the offer or a reminder.

The store editions also show the localized price of a permanent unlock before asking the store. A missing price or an unanswered store request must never start a store trial. In the direct download the website shows the price when the user chooses "Buy Online…".

For store trials the [desktop preview](../../apps/viareto/src/trial.rs) measures 336 hours from the store's verified original start. It uses an exclusive end time, including on the first event after sleep. Restoring settings, restarting, switching time zones or observing the same transaction twice must not start another term. An ownership change leaves the trial's original dates intact. A purchase keeps its effect when the trial expires. If the purchase is refunded, any time left on the trial remains available.

The [account and clock tests](../../research/store-access/src/trials.rs) use a simulated store and a supplied clock. They reject a future start and remember an observed expiration for the session. A real store implementation still needs to check cached dates, account changes and clock corrections across restarts. An untrusted local date alone cannot prove eligibility.

## Apply access to a click

Use the current result immediately. The [routing experiment](../../research/store-access/README.md#two-free-choices) treats the first two distinct visible choices in the user's order as the free pair. Two supported profiles in the same browser can fill both places. Count a saved application that resolves to a browser as that browser's default profile. When the saved destination is outside the pair, including a destination for a specific service, ask where to open the link. A work link could otherwise open silently in a personal profile. In the [desktop preview](../interface.md#free-mode) the user can reorder or uncheck a saved choice to change the pair. Do not write a filtered configuration to the settings file.

In free mode, suspend the user's rules while preserving managed policy and built-in services. Restrict selection before applying search and check the result again if the user answers an older picker. When a purchase is restored the application can use the existing choices and rules again.

The choice limit must leave the router's ordinary fallback intact. Two profiles of the same browser can both fail when that browser does not start. If this happens, another usable browser can still deliver the link. A batch that opened partly sends only the remaining links to that browser. The [tests](../../research/store-access/src/choices/tests.rs) cover both cases.

## Mac App Store

For a trial in a non-subscription app, [App Review Guideline 3.1.1](https://developer.apple.com/app-store/review/guidelines/#in-app-purchase) describes a separate free non-consumable and the terms to show before activation. The [first experiment](../../research/store-access/apple/Local.storekit) uses `14-day Trial` for that product. Read the verified transaction's [original purchase date](https://developer.apple.com/documentation/storekit/transaction/originalpurchasedate). This is separate from the date of the application download and the paid product.

Use a non-consumable product. Check [current entitlements](https://developer.apple.com/documentation/storekit/transaction/currententitlements) for a verified transaction for the right product and environment. Refunded and revoked purchases drop out of that sequence. Listen for [transaction updates](https://developer.apple.com/documentation/storekit/transaction/updates) while the application is open, including approvals that arrive later. Deliver the unlock before finishing a verified purchase. The [local trial](../reference/platforms.md#checking-a-purchase-in-a-running-application) found that even a running observer could miss an immediate purchase. Reconcile current ownership at launch and handle both sources idempotently.

For a user who requests restoration, [AppStore.sync()](https://developer.apple.com/documentation/storekit/appstore/sync%28%29) can prompt for authentication. Keep it out of startup and routing. Read the entitlements again after the request. The [local Xcode environment](https://developer.apple.com/documentation/xcode/setting-up-storekit-testing-in-xcode) can exercise a purchase without a store record. It cannot establish how long a particular account stays usable offline.

## Microsoft Store

The Store's [time-limited app trials](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/price-and-availability) offer 1, 7, 15 or 30 days. None gives the chosen 14 days with an explicit start inside the free app. A [durable add-on with an expiration](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/add-on/create-app-submission) can be acquired again when it expires. Before offering a trial, verify a way to restore one original start date for the same account. Keep the Windows trial open in [#47](https://github.com/stokaro/viareto/issues/47).

One option to test is a separate, zero-price durable add-on with an unlimited lifetime. Request it only when the user starts a trial in Settings. Its sole purpose is to record the start. Give the permanent purchase its own product and keep its license independent.

The [Windows experiment](../../research/store-access/README.md#check-a-windows-acquisition-date) matches the [licensed SKU to its acquisition date](../reference/platforms.md#identifying-a-windows-add-on-and-its-acquisition-date). Apply the 336-hour limit to that date. A permanent license for the trial product cannot extend the period. A missing or ambiguous date provides no new grant. A failed read must still let the existing period end on time.

Before adopting this option, confirm that [Partner Center pricing and availability](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/add-on/price-and-availability) allow a free durable product that users can acquire only when they opt in. Check that the date is stable after reinstalling, switching devices and reconnecting, and that a refund cannot start another trial. The local experiment cannot establish those conditions.

For permanent access, use a [durable add-on](https://learn.microsoft.com/en-us/windows/uwp/monetize/in-app-purchases-and-trials) with an unlimited lifetime. Look for an active license for that specific add-on in [StoreAppLicense.AddOnLicenses](https://learn.microsoft.com/en-us/windows/uwp/monetize/get-license-info-for-apps-and-add-ons). A license for the free application alone gives no access to the add-on.

[GetAppLicenseAsync](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storecontext.getapplicenseasync) can return cached licenses while offline. Read again when the store signals a license change or a user wants to recover a purchase. After a [purchase request](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storecontext.requestpurchaseasync), confirm the license again. A desktop application must associate the purchase UI with its window and use the UI thread.

The [Microsoft testing steps](https://learn.microsoft.com/en-us/windows/uwp/monetize/in-app-purchases-and-trials) require a Partner Center association and a Store installation for the modern API. The development MSIX used for sharing has a test identity. It cannot validate this path. The earlier simulator for a different API would give us no evidence about StoreContext.

## Before shipping

1. Settle the price, buyer terms and any entitlement across stores in [#3](https://github.com/stokaro/viareto/issues/3). Use the store's localized price when offering the purchase.
2. With the approved identities, check a clean install, canceled purchase, interrupted approval, successful purchase, refund and restoration on another installation. Check what happens when the user changes accounts during an outstanding request.
3. Disconnect after activation and restart. Check the real store cache and the behavior after reconnecting. Repeat with no cached information. Test a restart while approval is pending, including an explicit denial. Record which changes the store delivers and when.
4. Send links through each state while store requests are outstanding. Confirm one delivery, no purchase prompt and no disclosure of a clicked URL. Repeat after restoring and clearing settings. Verify that free mode applies no custom rules, offers at most two choices and keeps the full configuration for restoration.
5. Start a trial in Settings, reinstall, restore the original start and cross the deadline while offline. Check that the store does not let the same account start another period. Confirm that a paid user keeps access and a free user keeps the saved rules without running them.
