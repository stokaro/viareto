# Viareto for Mac, direct download

Build one Mac edition at a time. Both have the identifier `com.stokaro.viareto`. Quit Viareto and replace the old copy before switching. Test the default browser registration and extensions again. Export settings before switching because App Sandbox uses a different container. An export carries no purchase.

| Command on macOS | Activation | Distribution |
| --- | --- | --- |
| `cargo xtask store-package` | StoreKit, optional 14-day trial and non-consumable unlock | [Mac App Store](../mac-app-store/README.md), macOS 13+ |
| `cargo xtask paddle-package` | Optional 14-day offline trial, one payment on the website, key by email | Developer ID disk image, macOS 12+ with Shortcuts on 13+ |
| `cargo xtask package` | Unrestricted development build | Never publish this as the paid download |

Both paid editions start with two browsers or profiles and no custom rules. In the download, Settings > General > Start 14-Day Free Trial enables all features without an account, card or network connection. If no key is active at the deadline, the two-choice limit returns and custom rules stay saved but stop running. A key works before, during or after the trial.

The Mac keeps the trial start in `UserDefaults`, separately for sandbox and live builds. A local clock and preferences cannot guarantee one trial per person. Keep the Paddle price a one-time payment without a trial. The website shows the price.

Each purchase works only in the edition where it was made. An offline key has no automatic revocation or device limit. Confirm this policy, the price, the [buyer terms](https://viareto.com/terms), [refund policy](https://viareto.com/refunds), [privacy notice](https://viareto.com/privacy) and update arrangements before selling. Updates to the download are manual.

The website repository `stokaro/viareto.com` owns the customer documents in `legal/`. Edit those sources once. The [source code licenses](../../docs/decisions/licensing.md) describe separate rights.

## Local check without a Paddle account

Install Xcode, the repository's Rust toolchain, and both Apple targets. From the repository root on a Mac, with the signing variables unset, run

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
bash release/paddle/check-macos.sh
```

This builds a universal test image and checks the Swift verifier against [fixed test vectors](fixtures.txt). They contain a disposable public key, a valid sandbox code, and four rejection cases covering environment, app, signer and the old format. The build and tests need no store credentials, private key or server.

To check the sandbox app by hand, use the same test vectors.

```sh
export PADDLE_ENV=sandbox
export VIARETO_CHECKOUT_URL=https://checkout.example/viareto/
VIARETO_LICENSE_PUBLIC_KEY=$(head -n 1 release/paddle/fixtures.txt)
export VIARETO_LICENSE_PUBLIC_KEY
cargo xtask paddle-package
```

Open the app in `target/package/paddle-macos-sandbox/Viareto-VERSION-paddle-sandbox-unsigned.dmg` on a test Mac. The example website does not take payments.

1. On a fresh Mac account, open General offline. Check that the two-choice limit still applies. Choose Start 14-Day Free Trial and note the end time.
2. Restart offline. Check that the deadline stays the same and a third profile and a custom rule work. Try an invalid key and check that the trial continues.
3. Copy the entire second line of [fixtures.txt](fixtures.txt) and choose Settings > General > Paste License Key. Restart offline and check that full access remains.

## Sandbox purchase

1. Use a test build of [viareto.com](https://github.com/stokaro/viareto.com#paddle-billing) with a one-time sandbox price and a designated test mailbox. The trial runs on the Mac.
2. Repeat the sandbox build with the test site's HTTPS `/buy` URL and the sandbox **public** verification key for Viareto. The checkout and license issuer run separately. No issuer credentials belong in this repository, its workflows or the app.
3. On a clean account, test the two-choice limit, an invalid key, and a link that arrives while Settings is open. Set Viareto as the default browser. Choose Buy Online, cancel, then buy with a sandbox test card. Canceling leaves free mode intact. No link being routed should reach checkout.
4. Check that the designated tester receives one email. Replay the notification and check again. Paste the key and verify that custom rules and a third profile work after an offline restart. Test a new account with an exported settings file. It must still be free. Try the Mac App Store package separately and check that it shows only Apple controls.

## Before publishing the live image

Use the Viareto live verification key supplied through the protected release environment. Check its fingerprint against the issuer's public key before signing. Keep that key fixed across updates. The packager rejects both published test keys for a live build. A change of trust anchor requires a coordinated app update.

This pre-launch change accepts only v2 licenses for Viareto and the selected environment. Replace any v1 test codes. If any paid v1 codes have been issued, arrange replacements before releasing this build. The local trial date survives the change.

On a Mac with a clean release checkout, set `PADDLE_ENV=live`, `VIARETO_CHECKOUT_URL=https://viareto.com/buy`, and `VIARETO_LIVE_LICENSE_PUBLIC_KEY` to the 64 lowercase hex characters of the live public key. The sandbox variable cannot supply this value. Provide the [Developer ID signing and notarization settings](../../docs/development.md#package-for-macos) in the build environment.

- `VIARETO_SIGN_IDENTITY` must select the Developer ID Application certificate.
- `VIARETO_NOTARY_KEY`, `VIARETO_NOTARY_KEY_ID` and `VIARETO_NOTARY_ISSUER` supply the notarization credentials.

Run `cargo xtask paddle-package`. Check the notarized image on a clean Mac and verify its checksum. Only distribute `target/package/paddle-macos/Viareto-VERSION-paddle.dmg` and its checksum after the checks pass. Neither packaging command publishes anything.
