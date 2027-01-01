# The page in the Mac App Store

The texts and pictures for App Store Connect, in the languages of the application. `cargo xtask listing` checks them against [the limits of Apple](https://developer.apple.com/help/app-store-connect/reference/app-information/platform-version-information/), and `cargo xtask check` runs that too. [The steps before the first upload](../../docs/development.md#before-the-first-upload) say where the package comes from.

| File in `en-US` and `ru` | Field |
| --- | --- |
| `name.txt`, `subtitle.txt` | App Information: Name, Subtitle |
| `promotional.txt`, `description.txt`, `keywords.txt` | The version: Promotional Text, Description, Keywords |
| `products.txt` | In-App Purchases: display name and description of each product |
| `1-….png` to `5-….png` | The version: screenshots for the Mac, 1280 × 800 or its double. The first one also serves as the picture that App Review wants for each In-App Purchase, or take one of the page General |
| [`review-notes.txt`](review-notes.txt), for all languages | App Review Information: Notes |

The pictures show the windows that the application draws, with made-up sites, rules and profiles. `cargo xtask listing-pictures` takes them again, best on a screen with two pixels for each point. The captions are in `pictures.txt`.

## Answers for the forms

Check all three URLs in both English (U.S.) and Russian. Set the privacy policy in App Privacy and the support and marketing links on the macOS version page. The optional User Privacy Choices URL is blank. Keep the GitHub link in the review notes for source code.

| Question | Answer | Why |
| --- | --- | --- |
| Category | Utilities | `LSApplicationCategoryType` says the same |
| Privacy policy | `https://viareto.com/app-store/privacy` | The Privacy button in this edition opens the same notice without website checkout links |
| Support URL | `https://github.com/stokaro/viareto/blob/main/docs/support.md` | [Apple wants a contact on it](https://developer.apple.com/help/app-store-connect/reference/app-information/platform-version-information/), such as an email address. The page has one |
| Marketing URL | `https://viareto.com/` | The product website |
| App privacy | Data Not Collected | [Collecting means](https://developer.apple.com/app-store/app-privacy-details/) that data leaves the computer in a way that the seller or a partner can read later. The Mac App Store edition routes links locally. A shortener receives its own short URL when expansion is on |
| Age rating | None of the listed content, no unrestricted web access | Viareto shows no web pages. The browser of the user does |
| Encryption | Only the encryption of the operating system | HTTPS requests go through the TLS of macOS. The answer is a statement of the seller |
| Content rights | No content of others | The names and icons of installed browsers come from the user's computer |
| Sign-in for the review | Not needed | There are no accounts |
| Copyright | The year and the name of the seller | The store adds the sign |
| License agreement | The [standard one of Apple](https://www.apple.com/legal/internet-services/itunes/dev/stdeula/), unless the owner decides otherwise in [#3](https://github.com/stokaro/viareto/issues/3) | The PolyForm license in the repository is for the source code and allows no commercial use |
| Trader status in the EU | The owner's | [The store removes applications without it](https://developer.apple.com/help/app-store-connect/manage-compliance-information/manage-european-union-digital-services-act-trader-requirements/) in the European Union |
| Release | By hand | The first version should not appear before somebody has bought it once in the real store |

## Where to update the policy

The website builds the public notices from the same Markdown files in `stokaro/viareto.com` under `legal/`. Update the shared text there. Before submitting a build, check that the Privacy URL above works without signing in and has no purchase links. Keep the App Store privacy answers in sync with what this binary does. Apple handles [refunds for App Store orders](https://reportaproblem.apple.com/).

## What the owner decides

The price of `com.stokaro.viareto.full`, the seller, the terms and the day. None of them belongs into the repository before that.
