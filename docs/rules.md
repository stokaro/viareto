# Rules

How Viareto decides where a link goes. `viareto-cli route --dry-run LINK` shows the decision for one link, and `viareto-cli rules test LINK` shows which rule matches and why the ones before it do not.

## The order of a decision

1. A request that names its destination or asks for the picker gets it. Rules are not consulted.
2. While the key for the alternative browser is held, the link goes to the alternative browser. This wins over every rule.
3. Rules apply from the top. The first one that matches decides. Built-in rules for desktop apps, when they exist, come after the rules marked `before-apps` and before the ones marked `after-apps`.
4. Every other link opens in the primary browser. Until one is chosen, that is the first browser in the list.

Before the rules the link is unwrapped, expanded and cleaned, so a rule for `example.com` also matches a link to it inside a "safe link" wrapper. The HTTPS upgrade comes after the rules and only changes links that no rule handled.

## Conditions

A rule has link matchers, source apps, or both. With both, one matcher and one source app have to fit. A rule with only source apps matches every link from those apps. A rule without any condition never matches.

| Type | Matches | Example |
| --- | --- | --- |
| `domain` | The domain and all its subdomains | `x.com` matches `x.com` and `blog.x.com`, not `notx.com` |
| `hostname` | This host only | `x.com` matches `x.com`, not `blog.x.com` |
| `prefix` | The beginning of the link | `github.com/stokaro/` |
| `contains` | Text anywhere in the link | `/issues/` |
| `regex` | A regular expression | `^github\.com/[^/]+/[^/]+/pull/\d+` |

A matcher can list several values; one of them has to fit. All types compare the link without its scheme, without a user name and password, and without a leading `www.`. `domain`, `hostname`, `prefix` and `contains` ignore case. An internationalized host matches in its readable form and in its `xn--` form. `domain` and `hostname` accept a port, as in `localhost:3000`; without one, every port matches.

### Regular expressions

The engine is Rust's [`regex`](https://docs.rs/regex/latest/regex/#syntax). It takes time in proportion to the length of the link, so no expression can hang a click. In exchange it has no look-around (`(?=…)`, `(?!…)`, `(?<=…)`) and no backreferences (`\1`), which the reference application's engine has. An expression that uses them is reported as an error when the rule is checked and never when a link is clicked.

An expression matches anywhere in the link unless it has `^` or `$`, and it is sensitive to case. `(?i)` at its start ignores case.

### Source apps

The system names the app a click came from with certainty, as a guess, or not at all. A rule with source apps only accepts a certain answer. `accept_likely_source` accepts a guess too.

## Destinations

A browser, a browser profile, a private window, any app, the picker, or an automation. A rule can ask for a new window and for opening in the background. An option the destination does not have is left out, and the log says so. A link for a profile that is gone opens in the browser without one, with a message. While the browser's list of profiles cannot be read, the profile in the rule is used as it is.

When a destination cannot be used, because it was removed or does not start, the link opens in the primary browser and a message says why. If the primary browser fails, the first other browser in the list gets the link. There is one such step. After it the message says that the link did not open.

## Links do not go in circles

A link never goes back to the app it came from. A rule whose destination is the sender is passed over. When the sender is the primary browser, the picker asks. For a browser this only holds when the system is certain about the sender. Viareto and other link routers are never offered as a destination. A rule that names one anyway, because the user picked it as an app or edited the file, is refused like a destination that is not installed: the link opens in the primary browser with a message.

## Speed

`cargo bench -p viareto-core` measures a link against a thousand rules when none matches. The limit is one millisecond. On an Apple silicon Mac on 22 December 2026 the median was between 6 and 49 microseconds, depending on the type of matcher.

## Rules made from a choice

Shift with a choice in the picker, or the context menu of an entry, adds a rule that always opens the link's host there. The rule has one domain matcher with the host, without a leading `www.`, so it covers the subdomains as well. It goes to the end of the list. When a rule sent the link to the picker, the new rule goes before that one, because the first match wins. If a rule for the host and the browser exists, nothing is added.

## Rules in a file

"Export…" on the page Rules writes all rules to a file with the ending `.viareto-rules`, and "Import…" reads one. On macOS a double click on such a file opens the same import. The file is JSON:

```json
{
  "format": "viareto-rules",
  "version": 1,
  "platform": "macos",
  "rules": [
    {
      "id": "5f0c",
      "name": "Work in Chrome",
      "matchers": [{ "type": "domain", "values": ["example.com"] }],
      "target": { "type": "browser", "browser": "com.google.Chrome" }
    }
  ]
}
```

A rule has the fields it has in the [settings file](settings.md#format). `platform` is `macos`, `windows` or `linux` and can be missing. Raise `VERSION` in `crates/core/src/rules/file.rs` when a field changes its meaning; a new field does not raise it.

A file can come from anybody, so the import is careful:

- A file of more than 4 MB, with more than 1000 rules, in a newer version or of another kind is refused as a whole, and the message says why.
- The user sees what the file would add before anything is added. New rules go to the end of the list, so the user's own rules decide first. No rule is replaced. A rule that is there already is left out and counted.
- A rule that cannot be used stays out and is listed with the reason, such as a type of matcher that this version does not know.
- A rule that runs an automation is added switched off, and its automation is not confirmed.
- When the file comes from another platform, the preview says so, because browsers and apps have other identities there.

The rules files of the reference application are not supported yet: the format is not documented, and no export was available to read it from.
