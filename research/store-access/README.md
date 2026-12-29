# Store access during a click

This [#370](https://github.com/stokaro/viareto/issues/370) experiment is separate from the application. It tests the [proposed purchase flow](../../docs/decisions/store-purchases.md) without a price or production store identifiers. No Viareto binary links these tests.

## Delay a store response

From this directory, using the repository's Rust toolchain, run

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
```

The [test application](src/lib.rs) uses the real router, a fake store and fake browsers. It runs seven purchase scenarios, five trial scenarios and eleven additional routing cases under both the macOS and Windows platform settings. No operating system store API is involved in this part.

- Hold a read, purchase or restore request open while routing two links. A custom rule sends one to Chrome only with a verified purchase. Otherwise both go to Firefox. Assert the sequence after each click, then repeat after the store answers.
- Approve and revoke a purchase during a session. The settings export stays the same.
- Restart with a cached result. Reopen or import the same settings on a fresh installation with no cached information. Only a verified store response can unlock it. Resetting settings cannot take away a purchase.
- Let a slow lookup finish after a purchase and a late restore finish after revocation. Neither can undo the newer result.
- During pending approval, return an empty result, a failure, an unverified result or a cancellation. A second purchase must wait for an explicit outcome.
- Restart offline during approval with either no cached response or an earlier empty one. The same account must wait for a decision. A separate account may start its own purchase. Restart once more after approval or denial.
- Switch the simulated account during a read and reuse the request number. A reply or a listener event from the previous account cannot grant or revoke access or end a pending purchase.

Resetting the request counter alone let a reply from an old account unlock a new session. The model now gives each listener and its requests a local session number. It assumes the adapter can report a confirmed account change. Detection of that change in each store remains unverified.

The first version treated an empty read during approval as a denial and enabled another purchase. Keeping approval separate from ownership fixed the failure during one run. Restarting offline still offered a second purchase. The fake store now remembers that the same account has a pending request. This suppresses the second offer without granting access. The marker is never written to settings. The fake cache represents an operating system response in memory. It establishes no offline lifetime or store behavior after restart.

## Two free choices

The [routing adapter](src/choices.rs) uses [the desktop choice policy](../../apps/viareto/src/edition.rs). The [desktop tests](../../docs/development.md#trying-free-mode-in-tests) exercise that policy in the picker, menu and settings. The experiment for [#387](https://github.com/stokaro/viareto/issues/387) uses a temporary copy of the user's settings. It takes the first two available, visible browsers or profiles in the user's order. A profile counts once by its browser and profile ID. A missing profile uses no place. Reordering the list changes the pair. A hidden entry stays hidden unless all entries are hidden, when the trial falls back to ordinary destinations. A private window that someone explicitly lists is a separate choice in this experiment.

The [eleven additional cases](src/choices/tests.rs) check the picker, search, a saved shortlist, a running-browser filter, a temporary override, a direct target, missing profiles, services and managed rules. A user settings file cannot turn an ordinary rule into an organization policy. The model keeps managed rules and built-in service routing. Without a verified purchase it skips user rules. It never writes the reduced list or the reduced rule set back to settings.

Four failures changed the model.

- The original experiment applied the custom rule while approval was pending. The same link now opens in the primary browser until the store confirms ownership. Restoration reapplies the saved rule. A refund suspends it again.
- Limiting the list during both selection and launch left no fallback when the two choices were profiles of one broken browser. The trial now limits selection and keeps the ordinary fallback list for a launch failure. It also checks a two-link request when the first link already opened. Only the second link goes to the fallback.
- An automatic choice of a running or last-used browser could open a default profile outside the selected pair. The trial checks the actual target. If a saved destination or override would send the link outside the pair, it asks which of the available choices to use. It waits for the answer before opening the link.
- An application destination could resolve to a browser that was outside the pair. The trial uses the router's browser lookup, including names saved on another platform. Two named Chrome profiles leave no room for an additional default profile. An ordinary desktop application still works.

The tests use the real router and simulated destinations. Neither a profile in a fixture nor a successful simulated launch proves that a platform supports a particular profile. The store application will need to explain the limit, let the user change the selection, and refresh a visible picker when access changes. The test models a stale selection by submitting it again after a refund. The original link stays in the picker until the user chooses an available destination.

## Try the 14-day period

The [account tests](src/trials.rs) use the same [trial state](../../apps/viareto/src/trial.rs) as the desktop preview. Each transition checks what the actual router opens. A delayed or canceled request does not unlock a rule. A verified start works offline until the original end, including after a restart. Another account and a settings import receive no access from it. Approval after expiration restores the rule without another purchase request. A refund leaves any time remaining on the trial unchanged.

The simulator supplies the account change, the verified date and the clock. It cannot establish how either store handles a clock change, cached data or a second installation. See [the store proposal](../../docs/decisions/store-purchases.md#start-a-trial-in-settings).

## Observe a local Mac purchase

On a Mac with Xcode selected and [XcodeGen](https://github.com/yonaskolb/XcodeGen) on the path, run

```sh
bash apple/test.sh
```

The script generates a temporary project under the checkout's `target` directory. Each run has an independent application identifier, an ad hoc signature and a [local StoreKit configuration](apple/Local.storekit). The value in the price field is dummy data. The [XCTest](apple/Trial.swift) requires an empty [SKTestSession](https://developer.apple.com/documentation/storekittest/sktestsession), suppresses dialogs and accepts only verified Xcode transactions for the test products. It never calls `Product.purchase()` or `AppStore.sync()`. Each test removes its own transactions and the script removes the project.

Use a checkout outside the system temporary directory. On the Mac below, the same hosted test under `/private/tmp` returned `SKServiceErrorDomain` code 2 when simulating the purchase. A standalone executable also failed to load the test configuration. The application host under the checkout succeeded.

## Results on December 29, 2026

On macOS 27.3 arm64, Rust 1.100.1 passed all 18 cases.

The same 18 tests also passed on Windows Server Core 2022 x64 (10.0.20348.0). On the Mac, cargo-xwin 0.24.2 built the Windows test binary with `cargo xwin test --locked --offline --lib --no-run --target x86_64-pc-windows-msvc`. The linker could not load debug information for the static C runtime (LNK4099). The tests ran with `--test-threads=1` under ContainerUser in a temporary container without network access. They used the actual router with test destinations and a simulated store.

The native Mac test ran on Xcode 27.2 with XcodeGen 2.48.0. The script repeats the test in five launches of the temporary host.

A half-second delay between starting the listener and buying the product yielded both updates in one exploratory run. Removing the delay missed the initial grant in five consecutive launches even after the iterator was created. Waiting five seconds for the missing event did not help. All five launches could already read the purchase in the current entitlements.

The committed test checks current ownership independently of when the observer starts receiving changes. In five launches, the list was initially empty, included the verified transaction before and after finishing, and excluded it after the simulated refund. Each time the listener received the refund for that transaction. It missed the immediate purchase in those runs. A purchase event, when available, must refer to the same transaction. The test uses no fixed delay before buying.

Two separate attempts to simulate a pending purchase with [askToBuyEnabled](https://developer.apple.com/documentation/storekittest/sktestsession/asktobuyenabled) returned an immediate Xcode transaction. Adding `simulatesAskToBuyInSandbox(true)` to [the simulated external purchase](https://developer.apple.com/documentation/storekittest/sktestsession/buyproduct%28identifier%3Aoptions%3A%29) gave the same result. Neither attempt exercised an approval. Pending and declined purchases have only the model coverage above.

The second test sets a [simulated purchase date](https://developer.apple.com/documentation/storekit/product/purchaseoption/purchasedate%28_%3Arenewalbehavior%3A%29) one day in the past for the free non-consumable. It verifies a zero price, finishes that transaction and reads the original date back from StoreKit. Buying and then refunding the other product must leave that date unchanged. The Rust tests cover the end of the period without advancing the system clock.

A test that read the date only once failed in one of five launches ([#409](https://github.com/stokaro/viareto/issues/409)). The test now waits for the single verified grant to appear. It makes up to 50 reads at 100 ms intervals and fails if the date never arrives. In a separate run with ten launches, two first reads supplied the date, seven needed a second read and one needed a third. The test requested the free product once per launch. In all ten cases, StoreKit supplied the original date even after the paid transaction was refunded.

No account, real payment, store installation, offline license or cross-device restore was tested. The Windows half uses the Rust model only. The two stores need their own tests before [#47](https://github.com/stokaro/viareto/issues/47) can be closed.
