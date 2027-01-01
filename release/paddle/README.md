# Viareto for Mac, direct download

Build one Mac edition at a time. Both have the identifier `com.stokaro.viareto`. Quit Viareto and replace the old copy before switching. Test the default browser registration and extensions again. Export settings before switching because App Sandbox uses a different container. An export carries no purchase.

| Command on macOS | Activation | Distribution |
| --- | --- | --- |
| `cargo xtask store-package` | StoreKit, optional 14-day trial and non-consumable unlock | [Mac App Store](../mac-app-store/README.md), macOS 13+ |
| `cargo xtask paddle-package` | Optional 14-day offline trial, one payment on the website, key by email | Developer ID disk image, macOS 12+ with Shortcuts on 13+ |
| `cargo xtask package` | Unrestricted development build | Never publish this as the paid download |

Both paid editions start with two browsers or profiles and no custom rules. In the download, Settings > General > Start 14-Day Free Trial enables all features without an account, card or network connection. If no key is active at the deadline, the two-choice limit returns and custom rules stay saved but stop running. A key works before, during or after the trial.

The Mac keeps the trial start in `UserDefaults`, separately for sandbox and live builds. A local clock and preferences cannot guarantee one trial per person. Keep the Paddle price a one-time payment without a trial. The website shows the price.

Each purchase works only in the edition where it was made. An offline key has no automatic revocation or device limit. Confirm this policy, the price, the [buyer terms](https://viareto.com/terms), [refund policy](https://viareto.com/refunds) and [privacy notice](https://viareto.com/privacy) before selling. The download [updates itself](#updates).

The website repository `stokaro/viareto.com` owns the customer documents in `legal/`. Edit those sources once. The [source code licenses](../../docs/decisions/licensing.md) describe separate rights.

## Local check without a Paddle account

Install Xcode, the repository's Rust toolchain, both Apple targets and Node.js 24.2 or newer. From the repository root on a Mac, with the signing variables unset, run

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
bash release/paddle/check-macos.sh
```

This checks the delivery service, builds a universal test image, and tests the Swift verifier with a fresh key issued by the Node service. It never uses live accounts. For a repeatable manual check use the following public test fixture instead. The live packager rejects this public key.

```sh
export PADDLE_ENV=sandbox
export VIARETO_CHECKOUT_URL=https://checkout.example/viareto/
export VIARETO_LICENSE_PUBLIC_KEY=7a66c862312b37d9109e6154bbf48264d216e2fef4e71c91fa595008ebe7d125
export VIARETO_UPDATE_PUBLIC_KEY=pfIShU4dEXqPd5ObYNfDBiQWcXozk7estwzTnF9BamQ=
cargo xtask paddle-package
```

Open the app in `target/package/paddle-macos-sandbox/Viareto-VERSION-paddle-sandbox-unsigned.dmg` on a test Mac. The example website does not take payments.

1. On a fresh Mac account, open General offline. Check that the two-choice limit still applies. Choose Start 14-Day Free Trial and note the end time.
2. Restart offline. Check that the deadline stays the same and a third profile and a custom rule work. Try an invalid key and check that the trial continues.
3. Copy just the test key below and choose Settings > General > Paste License Key. Restart offline and check that full access remains.

```text
viareto.v1.sandbox.txn_01h123456789abcdefghjkmnpq.0vkK3SsnFiJMFlO_ylSSMqyen4pEnM-4jFrNb5Q85P_RQPSxnZJpCNKonWDT3aWri3vbJRwbBLPhUwjMIRJtDA
```

## Sandbox purchase

1. Follow the [checkout and delivery guide](service/README.md). Create a separate sandbox product and one-time price for **Viareto for Mac — Full Version**. Limit quantity to one. Use the approved seller name on the website. Configure a sandbox build of [viareto.com](https://github.com/stokaro/viareto.com#paddle-billing). Expose only the webhook endpoint of the delivery service. Back up the signing key and database.
2. Repeat the sandbox build with the sandbox site's HTTPS `/buy` URL and the public key printed by the sandbox service's key generator. Never put the private key, Paddle API key or webhook secret in the app, public site or source control.
3. On a clean account, test the two-choice limit, an invalid key, and a link that arrives while Settings is open. Set Viareto as the default browser. Choose Buy Online, cancel, then buy with a sandbox test card. Canceling leaves free mode intact. No link being routed should reach checkout.
4. Check that the designated tester receives one email. Replay the notification and check again. Paste the key and verify that custom rules and a third profile work after an offline restart. Test a new account with an exported settings file. It must still be free. Try the Mac App Store package separately and check that it shows only Apple controls.

## Before publishing the live image

Use a separate live catalog, key pair, website configuration, webhook endpoint and database. Confirm domain approval, test mail delivery and monitor the queue. Keep the same live public key across updates. Verify that the deployed service and build use the same public key. An already distributed app cannot accept a new key without an update.

On a Mac with a clean release checkout, set `PADDLE_ENV=live`, `VIARETO_CHECKOUT_URL=https://viareto.com/buy`, `VIARETO_LICENSE_PUBLIC_KEY` to the live public key, and `VIARETO_UPDATE_PUBLIC_KEY` to the one [for the updates](#the-key-once). Provide the [Developer ID signing and notarization settings](../../docs/development.md#package-for-macos) in the build environment.

- `VIARETO_SIGN_IDENTITY` must select the Developer ID Application certificate.
- `VIARETO_NOTARY_KEY`, `VIARETO_NOTARY_KEY_ID` and `VIARETO_NOTARY_ISSUER` supply the notarization credentials.

Run `cargo xtask paddle-package`. Check the notarized image on a clean Mac and verify its checksum. Only distribute `target/package/paddle-macos/Viareto-VERSION-paddle.dmg` and its checksum after the checks pass. Neither packaging command publishes anything.

## Updates

[Sparkle](../../docs/decisions/updates.md#the-direct-download-for-the-mac) in the download looks for new versions on viareto.com. A build for the sandbox asks `http://localhost:8043/mac.xml` instead. `VIARETO_UPDATE_FEED` names another port there.

### The key, once

The key signs the feed, the notes and the image. An application that is already installed accepts nothing without it. On the owner's Mac, after `cargo xtask paddle-package` or `update-feed` has brought Sparkle to the target folder:

```sh
target/sparkle/2.11.2/bin/generate_keys --account viareto
```

macOS keeps the private half in the login keychain, under the account `viareto`. The command prints the public half for `VIARETO_UPDATE_PUBLIC_KEY`. Then make a copy for the case that this Mac is lost, put it into the password manager and delete the file:

```sh
target/sparkle/2.11.2/bin/generate_keys --account viareto -x viareto-update-key
```

Never put the private half into the repository, CI or a server. Without the key and its copy nobody can update the installed applications any more.

### For each version

1. Raise the version, and write `release/notes/<version>/en.md` and `ru.md`. The first line is `# Viareto <version>`. A test checks that they are there.
2. Build and check the [live image](#before-publishing-the-live-image). Publish it as the GitHub release `v<version>`, with its checksum.
3. Run `PADDLE_ENV=live cargo xtask update-feed`. macOS asks for the key. The command signs, checks the result and writes these files into `target/package/paddle-macos/website`:

   | File | On the website | What it is |
   | --- | --- | --- |
   | `updates/mac.xml` | `/updates/mac.xml` | The feed. The next version replaces it |
   | `updates/Viareto-<version>-paddle.en.md` and `.ru.md` | `/updates/…` | What is new, for the window of the updater |
   | `changelog/<version>.json` | The source of `/changelog` | The version, the date, the image with its size and checksum, the oldest macOS and the notes in both languages |

4. Publish them without any change. A single other byte makes the signature wrong, and then Viareto shows an error instead of the new version. Put the image online first, because the feed names it.
5. Install the version from before on a test Mac and let it update itself.

To take a version back, publish a higher one. Sparkle never goes back to a lower number.
