# Checking a one-time purchase

In [both store editions](editions.md#free-mode-in-the-two-stores), a user can choose two browsers or profiles in total for free. A one-time purchase allows more choices and custom rules. This is a technical proposal for [#47](https://github.com/stokaro/viareto/issues/47). The [experiments](../../research/store-access/README.md) run separately from Viareto. No build currently asks a store about a purchase.

## Keep a click independent of the store

Handle the purchase in the store edition of the desktop application. At startup, listen for changes and read the store's current information in the background. Only an explicit purchase or restore action can lead to store UI. If the store is slow or unavailable, let a click go through the normal router immediately. Never retry a link when the purchase status changes.

Keep two facts separate. One is whether the store has confirmed ownership. The other is whether a purchase is waiting for approval. A read that shows no purchase while approval is pending cannot tell us whether someone declined it. Prevent a second purchase during that wait. After a definitive approval, denial or revocation, discard late answers to earlier requests. A network error or a result that cannot be verified grants nothing and is no reason to revoke an existing verified purchase.

In the [restart experiment](../../research/store-access) the simulated store remembers a pending request for the same account. That fact prevents a second offer and grants no access. Each adapter still needs a way to recognize a pending purchase after restart and to recover if the store never reports a decision.

When the store confirms an account change, start a new session, drop the previous state and ignore replies and events from its old listener. A local session number suffices for that comparison. The [test model](../../research/store-access) simulates this notification. The store adapters still need to establish how to recognize the change.

Leave the entitlement with the store. A settings export, shared folder, import or reset cannot move or revoke it. Give the store no link, browser choice, rule, history or script. Keep transaction details out of diagnostics. The CLI, the core and Linux need no store client. The store edition still needs a privacy review of its actual requests before it ships.

## Apply access to a click

Use the current result immediately. The [routing experiment](../../research/store-access/README.md#two-free-choices) treats the first two distinct visible choices in the user's order as the free pair. Two supported profiles in the same browser can fill both places. Count a saved application that resolves to a browser as that browser's default profile. When the saved destination is outside the pair, including a destination for a specific service, ask where to open the link. A work link could otherwise open silently in a personal profile. In the [desktop preview](../interface.md#free-mode-in-the-desktop-tests) the user can reorder or uncheck a saved choice to change the pair. Do not write a filtered configuration to the settings file.

In free mode, suspend the user's rules while preserving managed policy and built-in services. Restrict selection before applying search and check the result again if the user answers an older picker. When a purchase is restored the application can use the existing choices and rules again.

The choice limit must leave the router's ordinary fallback intact. Two profiles of the same browser can both fail when that browser does not start. If this happens, another usable browser can still deliver the link. A batch that opened partly sends only the remaining links to that browser. The [tests](../../research/store-access/src/choices/tests.rs) cover both cases.

## Mac App Store

Use a non-consumable product. Check [current entitlements](https://developer.apple.com/documentation/storekit/transaction/currententitlements) for a verified transaction for the right product and environment. Refunded and revoked purchases drop out of that sequence. Listen for [transaction updates](https://developer.apple.com/documentation/storekit/transaction/updates) while the application is open, including approvals that arrive later. Deliver the unlock before finishing a verified purchase. The [local trial](../reference/platforms.md#checking-a-purchase-in-a-running-application) found that even a running observer could miss an immediate purchase. Reconcile current ownership at launch and handle both sources idempotently.

For a user who requests restoration, [AppStore.sync()](https://developer.apple.com/documentation/storekit/appstore/sync%28%29) can prompt for authentication. Keep it out of startup and routing. Read the entitlements again after the request. The [local Xcode environment](https://developer.apple.com/documentation/xcode/setting-up-storekit-testing-in-xcode) can exercise a purchase without a store record. It cannot establish how long a particular account stays usable offline.

## Microsoft Store

Use a [durable add-on](https://learn.microsoft.com/en-us/windows/uwp/monetize/in-app-purchases-and-trials) with an unlimited lifetime. Look for an active license for that specific add-on in [StoreAppLicense.AddOnLicenses](https://learn.microsoft.com/en-us/windows/uwp/monetize/get-license-info-for-apps-and-add-ons). A license for the free application alone gives no access to the add-on.

[GetAppLicenseAsync](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storecontext.getapplicenseasync) can return cached licenses while offline. Read again when the store signals a license change or a user wants to recover a purchase. After a [purchase request](https://learn.microsoft.com/en-us/uwp/api/windows.services.store.storecontext.requestpurchaseasync), confirm the license again. A desktop application must associate the purchase UI with its window and use the UI thread.

The [Microsoft testing steps](https://learn.microsoft.com/en-us/windows/uwp/monetize/in-app-purchases-and-trials) require a Partner Center association and a Store installation for the modern API. The development MSIX used for sharing has a test identity. It cannot validate this path. The earlier simulator for a different API would give us no evidence about StoreContext.

## Before shipping

1. Settle the price, buyer terms and any entitlement across stores in [#3](https://github.com/stokaro/viareto/issues/3). Use the store's localized price when offering the purchase.
2. With the approved identities, check a clean install, canceled purchase, interrupted approval, successful purchase, refund and restoration on another installation. Check what happens when the user changes accounts during an outstanding request.
3. Disconnect after activation and restart. Check the real store cache and the behavior after reconnecting. Repeat with no cached information. Test a restart while approval is pending, including an explicit denial. Record which changes the store delivers and when.
4. Send links through each state while store requests are outstanding. Confirm one delivery, no purchase prompt and no disclosure of a clicked URL. Repeat after restoring and clearing settings. Verify that free mode applies no custom rules, offers at most two choices and keeps the full configuration for restoration.
