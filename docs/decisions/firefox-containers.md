# Decision: links into the containers of Firefox

Status: decided on 27 December 2026 for [#60](https://github.com/stokaro/viareto/issues/60), after trials with Firefox ESR 153, 162, 163 beta and 164 Nightly.

## Question

Firefox has no switch and no address for a container. <https://bugzilla.mozilla.org/show_bug.cgi?id=1726634> Only an extension can open a tab in one. How does a link get from Viareto to the extension, whether Firefox runs or not, so that no web page can use the same way?

## Decision

The own extension of Viareto, with a parcel and a number.

1. Viareto writes the links and the number of the container into a file in its private folder. The name of the file has 32 random digits.
2. It starts Firefox, in the right profile, with `ext+viareto:` and these digits. Firefox shows a page of the extension.
3. The page asks `viareto-cli` for the parcel over native messaging. Viareto renames the file, so only one can have it, and only once.
4. The page opens the tabs with `tabs.create` and `cookieStoreId`, says how it went, and closes itself.
5. When nobody fetches the parcel, or the tab does not open, Viareto takes it back and opens the link in the profile without the container, with a message.

```mermaid
sequenceDiagram
    participant V as Viareto
    participant F as Firefox
    participant X as Extension
    participant C as viareto-cli
    V->>V: writes the parcel
    V->>F: ext+viareto:NUMBER
    F->>X: shows its page
    X->>C: { "ask": "container", "token": "NUMBER" }
    C->>X: the links and the container
    X->>F: opens the tabs
    X->>C: { "ask": "opened" }
    C-->>V: how it went
```

## Reasons

- **No signature is needed.** The address has no link in it. A web page can lead to the scheme after Firefox has asked the user, and gets nothing without a number.
- **Nothing is changed on the way.** The link goes through a file and a message, not through an address. `%20`, `+`, `&`, `#` and letters outside of ASCII arrive as they were.
- **Nothing leaks.** Firefox without the extension searches the web for an address with a scheme that it does not know. It searches for a number then.
- **It works with a closed Firefox.** Native messaging alone does not, because the browser starts it.
- **One permission.** `cookies` is what `cookieStoreId` needs. The list of containers comes from the files of the profile, so the extension does not ask for `contextualIdentities`, which switches containers on in the profile.

## What else was considered

| Way | Why not |
| --- | --- |
| [Open URL in Container](https://github.com/honsiorovskyi/open-url-in-container), which Browsers uses | Another extension to install, last changed in 2020. It asks for each link, or takes a signature with a key that the user copies |
| A link in the address, with a signature | The key has to get into each profile, and the link goes through the address, where Firefox can change it or search for it |
| A connection that the extension keeps open | It is there only while Firefox runs, and one program for each profile would run all the time |

## Limits

- The extension has to be in each profile, and the user has to allow it there.
- A tab of the extension is there for a moment.
- `tabs.create` opens web pages only. A page from the disk opens without the container.
