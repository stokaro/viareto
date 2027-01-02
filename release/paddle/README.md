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

Install Xcode, the repository's Rust toolchain, and both Apple targets. From the repository root on a Mac, with the signing variables unset, run

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
bash release/paddle/check-macos.sh
```

This builds a universal test image and checks the Swift verifier against [fixed test vectors](fixtures.txt). They contain a disposable public key, a valid sandbox code, and three rejection cases covering the environment, app and signer. The build and tests need no store credentials, private key or server.

To check the sandbox app by hand, use the same test vectors.

```sh
export PADDLE_ENV=sandbox
export VIARETO_CHECKOUT_URL=https://checkout.example/viareto/
VIARETO_LICENSE_PUBLIC_KEY=$(head -n 1 release/paddle/fixtures.txt)
export VIARETO_LICENSE_PUBLIC_KEY
export VIARETO_UPDATE_PUBLIC_KEY=pfIShU4dEXqPd5ObYNfDBiQWcXozk7estwzTnF9BamQ=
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

Use the Viareto live verification key pinned in the [manual workflow](../../.github/workflows/paddle-release.yml). Check the SHA-256 of its 32 decoded bytes against the issuer's public key before signing. Keep that key fixed across updates. The packager rejects the published test key for a live build. A change of trust anchor requires a coordinated app update.

### Prepare a draft in GitHub Actions

1. Restrict the dedicated `paddle-release` environment to the `main` branch and require a release reviewer. Check the [Apple credentials](../../docs/development.md#package-for-macos) already used by **Verify macOS signing**. That workflow checks the unrestricted build. Keep it separate.
2. On the owner's Mac, [set up Sparkle once](#the-key-once). Set the Actions variable `VIARETO_UPDATE_PUBLIC_KEY` to the public half. Compare it with the key in the owner's Keychain before approving each run. Keep both the Sparkle private key and the license issuer's private key out of GitHub.
3. After CI passes on the desired commit, choose **Actions → Prepare Paddle release → Run workflow** on `main`. Enter the exact stable workspace version, for example `1.0.0`. Verify the commit and both release notes before approving the job. No tag or release for this version should exist yet.
4. The job checks the current commit on `main` before signing and again before uploading. It runs `cargo xtask paddle-package`, checks the ticket and checksum, then creates a **draft** for `v<version>` at the build commit. It never publishes or uploads Actions artifacts. If an upload fails, inspect the draft and its assets before retrying. The workflow never replaces a tag or draft.
5. On the owner's Mac, check out that exact commit in a clean working copy. Download both draft assets into a fresh `target/package/paddle-macos` folder. For version 1.0.0, run `(cd target/package/paddle-macos && shasum -a 256 -c Viareto-1.0.0-paddle.dmg.sha256)`. Check the image on a clean Mac, including Gatekeeper, the trial, Buy Online and activation. Verify the draft tag and target commit before publishing. Use these same downloaded bytes for [the update feed](#for-each-version).

### Build locally

On a Mac with a clean release checkout, set `PADDLE_ENV=live`, `VIARETO_CHECKOUT_URL=https://viareto.com/buy`, `VIARETO_LIVE_LICENSE_PUBLIC_KEY` to the 64 lowercase hex characters of the live public key, and `VIARETO_UPDATE_PUBLIC_KEY` to the one [for the updates](#the-key-once). The sandbox variable cannot supply the license key. Provide the [Developer ID signing and notarization settings](../../docs/development.md#package-for-macos) in the build environment.

- `VIARETO_SIGN_IDENTITY` must select the Developer ID Application certificate.
- `VIARETO_NOTARY_KEY`, `VIARETO_NOTARY_KEY_ID` and `VIARETO_NOTARY_ISSUER` supply the notarization credentials.

Run `cargo xtask paddle-package`. Check the notarized image on a clean Mac and verify its checksum. Only distribute `target/package/paddle-macos/Viareto-VERSION-paddle.dmg` and its checksum after the checks pass. Neither packaging command publishes anything.

## Updates

[Sparkle](../../docs/decisions/updates.md#the-direct-download-for-the-mac) in the download looks for new versions on viareto.com. A build for the sandbox asks `http://localhost:8043/mac.xml` instead. `VIARETO_UPDATE_FEED` names another port there.

### The key, once

The key signs the feed, the notes and the image. An application that is already installed accepts nothing without it. On the owner's Mac, run the [local check](#local-check-without-a-paddle-account) first to fetch Sparkle. Generate the update key once.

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
2. Build and check the [live image](#before-publishing-the-live-image). Publish the approved GitHub release `v<version>` with `Viareto-<version>-paddle.dmg` and `Viareto-<version>-paddle.dmg.sha256`.
3. Run `PADDLE_ENV=live cargo xtask update-feed`. macOS asks for the key. The command signs, checks the result and writes these files into `target/package/paddle-macos/website`:

   | File | On the website | What it is |
   | --- | --- | --- |
   | `updates/mac.xml` | `/updates/mac.xml` | The feed. The next version replaces it |
   | `updates/Viareto-<version>-paddle.en.md` and `.ru.md` | `/updates/…` | What is new, for the window of the updater |
   | `changelog/<version>.json` | The source of `/changelog` | The version, the date, the image with its size and checksum, the oldest macOS and the notes in both languages |

4. Publish them without any change. A single other byte makes the signature wrong, and then Viareto shows an error instead of the new version. Put the image online first, because the feed names it.
5. Install the version from before on a test Mac and let it update itself.

To take a version back, publish a higher one. Sparkle never goes back to a lower number.
